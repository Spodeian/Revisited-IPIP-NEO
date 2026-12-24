# This repo's checks. Sourced by tools/local-ci.sh, which explains `step`, `fresh`, `slow`,
# `skip`, `gap` and `missing`. GitHub Actions repeats them on `main` (.github/workflows).

# The version-bump check compares a release PR with main; GitHub Actions does it there.
fresh "licences and advisories" cargo deny --all-features check licenses advisories
step "fmt" cargo fmt --all -- --check

step "clippy" cargo clippy "${PKGS[@]}" --all-targets -- -D warnings
step "tests" run_tests --profile ci

if in_scope web; then
  # Never --all-features: the Leptos render modes exclude each other.
  step "wasm32 clippy" cargo clippy -p web --target wasm32-unknown-unknown --features hydrate -- -D warnings
else
  skip "wasm32 clippy" "web not changed"
fi
if command -v cargo-leptos >/dev/null && command -v wasm-bindgen >/dev/null; then
  slow step "web build" cargo run -p xtask -- build --env preview --skip-check
  slow step "e2e" bash -c 'cd e2e && { [ -d node_modules ] || npm ci; } && npx playwright test --trace off'
else
  slow missing "web build" "cargo-leptos and wasm-bindgen"
fi
if [ -z "${ANDROID_NDK_HOME:-}" ]; then
  slow gap "android check" "set ANDROID_NDK_HOME"
elif command -v cargo-ndk >/dev/null; then
  slow step "android check" cargo ndk -t arm64-v8a check -p native
else
  slow missing "android check" cargo-ndk
fi
if [ "$(uname)" = Darwin ]; then step "ios check" cargo check -p native --target aarch64-apple-ios-sim; else skip "ios check" "needs macOS"; fi
