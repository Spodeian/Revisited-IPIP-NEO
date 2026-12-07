#!/usr/bin/env bash
# Runs this repo's checks (tools/ci-steps.sh), records pass or fail for the commit and posts
# the `local-ci` status. The same file in every repo (ecosystem plan §11.4).
#
#   bash tools/local-ci.sh
#
# A result is recorded only for a clean working tree, because otherwise it would not describe
# the commit. Records and logs live inside .git, so they never dirty the tree.
set -u
cd "$(git rev-parse --show-toplevel)" || exit 2
_records="$(cd "$(git rev-parse --git-common-dir)" && pwd)/local-ci"
LOG=${LOG:-$_records/logs}
mkdir -p "$LOG"
_failed=0
_skipped=()

# For tools/ci-steps.sh:
#   step name command...   run a check
#   skip name reason       this machine cannot run it (another OS, no browser driver, no NDK)
#   missing name tool      a tool that could be installed is not: that is a failure
step() {
  local name=$1 log
  shift
  log="$LOG/$(printf '%s' "$name" | tr -c 'A-Za-z0-9' '_').log"
  if "$@" >"$log" 2>&1; then echo "PASS $name"; else
    echo "FAIL $name (see $log)"
    _failed=1
  fi
}
skip() {
  echo "SKIP $1 ($2)"
  _skipped+=("$1")
}
missing() {
  echo "FAIL $1 (install $2)"
  _failed=1
}

# Untracked files count whatever the user's git settings say: the build could be using one.
_clean() { [ -z "$(git status --porcelain --untracked-files=all --ignore-submodules=none)" ]; }
_sha=$(git rev-parse HEAD)
_was_clean=0
_clean && _was_clean=1

. tools/ci-steps.sh

if [ $_failed = 0 ]; then _result=pass _state=success; else _result=fail _state=failure; fi
if [ $_was_clean = 1 ] && _clean && [ "$(git rev-parse HEAD)" = "$_sha" ]; then
  _description=$_result
  [ ${#_skipped[@]} -gt 0 ] && _description="$_result; skipped: $(printf '%s, ' "${_skipped[@]}" | sed 's/, $//')"
  # First line is the verdict the hook reads; the second says what it did not cover.
  printf '%s\n%s\n' "$_result" "$_description" >"$_records/$_sha"
  # GitHub only takes a status for a commit it has, and descriptions of 140 characters.
  gh api "repos/{owner}/{repo}/statuses/$_sha" -f context=local-ci -f state=$_state \
    -f description="${_description:0:140}" >/dev/null 2>&1 ||
    echo "note: status not posted (push the commit, then run again)"
  echo "recorded $_description for $_sha"
else
  echo "not recorded: commit your changes first"
fi
exit $_failed
