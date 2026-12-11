# This repo's checks. Sourced by tools/local-ci.sh, which explains `step`, `fresh`, `slow`,
# `skip`, `gap` and `missing`. GitHub Actions repeats them on `main` (.github/workflows).

# The version-bump check compares a release PR with main; GitHub Actions does it there.
fresh "licences and advisories" cargo deny --all-features check licenses advisories
step "fmt" cargo fmt --all -- --check
step "clippy" cargo clippy --workspace --exclude desktop --all-targets --all-features -- -D warnings
step "tests" cargo nextest run --workspace --exclude desktop --profile ci
step "wasm32 check" cargo check -p web --target wasm32-unknown-unknown
if command -v trunk >/dev/null; then
  slow step "web build" trunk build --release
else
  slow missing "web build" trunk
fi
