# This repo's checks. Sourced by tools/local-ci.sh, which explains `step`, `fresh`, `slow`,
# `skip`, `gap` and `missing`. GitHub Actions repeats them on `main` (.github/workflows).

# The version-bump check compares a release PR with main; GitHub Actions does it there.
fresh "licences and advisories" cargo deny --all-features check licenses advisories
step "fmt" cargo fmt --all -- --check

ipip_pkgs=()
for p in shared app web; do
  in_scope "$p" && ipip_pkgs+=(-p "$p")
done
if [ ${#ipip_pkgs[@]} -gt 0 ]; then
  _all_pkgs=("${PKGS[@]}")
  PKGS=("${ipip_pkgs[@]}")
  step "clippy" cargo clippy "${PKGS[@]}" --all-targets --all-features -- -D warnings
  step "tests" run_tests --profile ci
  PKGS=("${_all_pkgs[@]}")
  unset _all_pkgs
else
  skip "clippy" "only desktop changed"
  skip "tests" "only desktop changed"
fi

if in_scope web; then
  step "wasm32 check" cargo check -p web --target wasm32-unknown-unknown
else
  skip "wasm32 check" "web not changed"
fi
if command -v trunk >/dev/null; then
  slow step "web build" trunk build --release
else
  slow missing "web build" trunk
fi
if [ -z "${ANDROID_NDK_HOME:-}" ]; then
  slow gap "android check" "set ANDROID_NDK_HOME"
elif command -v cargo-ndk >/dev/null; then
  slow step "android check" cargo ndk -t arm64-v8a check -p app
else
  slow missing "android check" cargo-ndk
fi
if [ "$(uname)" = Darwin ]; then step "ios check" cargo check -p app --target aarch64-apple-ios-sim; else skip "ios check" "needs macOS"; fi
