# Mirrors the jobs of .github/workflows/ci.yml. Sourced by tools/local-ci.sh, which provides
# `step`, `skip` and `missing` (see there).
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 RUSTC_WRAPPER=""

# The version-bump check compares a release PR with main; GitHub Actions does it there.
# The wasm browser tests in ci.yml end in `|| true`, so they gate nothing and are left out.
step "licences and advisories" cargo deny --all-features check licenses advisories
step "fmt" cargo fmt --all -- --check
step "clippy" cargo clippy --workspace --exclude desktop --all-targets --all-features -- -D warnings
step "tests" cargo nextest run --workspace --exclude desktop --profile ci
