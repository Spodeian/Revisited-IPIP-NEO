#!/usr/bin/env bash
# Runs this repo's checks (tools/ci-steps.sh), records pass or fail for the commit and posts
# a commit status. The same file in every repo (ecosystem plan §11.4).
#
#   bash tools/local-ci.sh --quick   before merging into dev: leaves out the slow steps
#   bash tools/local-ci.sh           everything; the only result that lets a commit reach main
#
# A result is recorded only for a clean working tree, because otherwise it would not describe
# the commit. Each step that passes is also remembered for the tree it ran on, so a full run
# after a quick one, a retry after a failure, or a run on a merge commit with the same files
# repeats only what has not passed yet. Records live in .git, shared by all worktrees; logs
# are per worktree. Several runs may go at once: see _take_slot.
set -u
cd "$(git rev-parse --show-toplevel)" || exit 2
# Every repo's dev profile says the same, so checks and everyday builds share their output.
export CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_PROFILE_TEST_DEBUG=line-tables-only
# sccache saved no time here when measured (its cached builds took as long), and it breaks the C
# builds of crates such as mimalloc on Windows.
export RUSTC_WRAPPER=""
_quick=0
case ${1:-} in
  '') ;;
  --quick) _quick=1 ;;
  *) echo "usage: bash tools/local-ci.sh [--quick]" >&2; exit 2 ;;
esac
_records="$(cd "$(git rev-parse --git-common-dir)" && pwd)/local-ci"
LOG=${LOG:-$(git rev-parse --absolute-git-dir)/local-ci/logs}
mkdir -p "$LOG" "$_records/steps" "$_records/quick"
find "$_records/steps" -type f -mtime +14 -delete
_failed=0
_skipped=()
_gaps=()
_later=()

# --- Sharing the machine ---------------------------------------------------------------
# At most LOCAL_CI_SLOTS runs (default 2) build at the same time on this machine, whatever
# repo or agent they belong to; others wait. Runs share the cores evenly, and each slot has
# its own port for browser tests ($E2E_PORT), so one run can never test another's site.
_slots=${LOCAL_CI_SLOT_DIR:-$HOME/.cache/local-ci/slots}
_slot=
_cores=$(nproc 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 4)
_holder_alive() { # slot directory
  local pid
  pid=$(cat "$1/pid" 2>/dev/null) || pid=
  # No pid yet: its owner is between the two commands that claim it, unless that was long ago.
  [ -n "$pid" ] || { [ -z "$(find "$1" -maxdepth 0 -mmin +1 2>/dev/null)" ]; return; }
  # The command line too, because process ids are reused.
  { tr '\0' ' ' <"/proc/$pid/cmdline" || ps -p "$pid" -o args=; } 2>/dev/null | grep -q local-ci
}
_take_slot() {
  local i told=0
  [ -z "$_slot" ] || return 0
  if [ -n "${GITHUB_ACTIONS:-}" ] || [ -n "${LOCAL_CI_SLOT:-}" ]; then
    _slot=${LOCAL_CI_SLOT:-0} # a runner of its own, or a run inside another
    return
  fi
  mkdir -p "$_slots"
  while :; do
    for ((i = 1; i <= ${LOCAL_CI_SLOTS:-2}; i++)); do
      if mkdir "$_slots/$i" 2>/dev/null; then
        echo $$ >"$_slots/$i/pid"
        _slot=$i
        export LOCAL_CI_SLOT=$i
        trap 'rm -rf "${_slots:?}/${_slot:?}"' EXIT
        return
      fi
      _holder_alive "$_slots/$i" || rm -rf "${_slots:?}/$i"
    done
    [ $told = 1 ] || echo "waiting: ${LOCAL_CI_SLOTS:-2} other runs are using this machine"
    told=1
    sleep "${LOCAL_CI_POLL:-5}"
  done
}
_share_cores() {
  local runs
  runs=$(find "$_slots" -mindepth 1 -maxdepth 1 -type d 2>/dev/null | wc -l)
  [ "$runs" -ge 1 ] || runs=1
  export CARGO_BUILD_JOBS=$(((_cores + runs - 1) / runs))
  # A linking job can need gigabytes, so allow one per 2 GB of free memory and swap (this
  # run's share of it). Where /proc/meminfo does not exist, only the cores limit.
  local fit
  fit=$(awk -v runs="$runs" '/^(MemFree|SwapFree):/ { kb += $2 } END { if (kb) print int(kb / 2097152 / runs) }' \
    "${LOCAL_CI_MEMINFO:-/proc/meminfo}" 2>/dev/null || true)
  if [ -n "$fit" ] && [ "$fit" -lt "$CARGO_BUILD_JOBS" ]; then
    CARGO_BUILD_JOBS=$((fit > 2 ? fit : 2))
  fi
  export NEXTEST_TEST_THREADS=$CARGO_BUILD_JOBS
  export E2E_PORT=$((8800 + _slot * 10))
}

# --- For tools/ci-steps.sh -------------------------------------------------------------
#   step name command...    run a check. It must stand alone: anything it reads that another
#                           step builds could be missing or from another commit, so build and
#                           test in one step
#   fresh name command...   a check whose answer changes without the files changing (security
#                           advisories, comparison with main), so a past pass is not reused
#   slow step|fresh ...     left out of a --quick run
#   skip name reason        cannot run on this operating system
#   gap name reason         could run here but is not set up; tools/release.sh refuses it
#   missing name tool       a required tool is not installed: that is a failure
_run() { # reusable? name command...
  local reuse=$1 name=$2 log key start=$SECONDS
  shift 2
  log="$LOG/$(printf '%s' "$name" | tr -c 'A-Za-z0-9' '_').log"
  key=$(printf '%s\n' "$_inputs" "$name" "$@" | git hash-object --stdin)
  if [ "$reuse" = 1 ] && [ $_was_clean = 1 ] && [ -f "$_records/steps/$key" ]; then
    echo "KEEP $name (already passed on these files)"
    return
  fi
  _take_slot
  _share_cores
  start=$SECONDS
  if "$@" >"$log" 2>&1; then
    echo "PASS $name ($((SECONDS - start))s)"
    [ "$reuse" = 1 ] && _unchanged && : >"$_records/steps/$key"
  else
    echo "FAIL $name ($((SECONDS - start))s, see $log)"
    _failed=1
  fi
}
step() { _run 1 "$@"; }
fresh() { _run 0 "$@"; }
slow() {
  if [ $_quick = 1 ]; then
    echo "LATER $2"
    _later+=("$2")
  else "$@"; fi
}
skip() {
  echo "SKIP $1 ($2)"
  _skipped+=("$1")
}
gap() {
  echo "GAP  $1 ($2)"
  _gaps+=("$1")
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
_unchanged() { [ $_was_clean = 1 ] && _clean && [ "$(git rev-parse HEAD)" = "$_sha" ]; }
# What a step's result depends on. Cargo.lock by itself, for a repo that does not commit it.
_inputs=$(git rev-parse 'HEAD^{tree}'; rustc -vV 2>/dev/null; [ ! -f Cargo.lock ] || git hash-object Cargo.lock)

. tools/ci-steps.sh

if [ $_failed = 0 ]; then _result=pass _state=success; else _result=fail _state=failure; fi
if _unchanged; then
  _list() { printf '; %s: %s' "$1" "$(shift; printf '%s, ' "$@" | sed 's/, $//')"; }
  _description=$_result
  [ ${#_gaps[@]} = 0 ] || _description+=$(_list "not set up" "${_gaps[@]}")
  [ ${#_skipped[@]} = 0 ] || _description+=$(_list skipped "${_skipped[@]}")
  # A quick run must never satisfy the hook or the status that guards main.
  _context=local-ci _record="$_records/$_sha"
  if [ ${#_later[@]} -gt 0 ]; then
    _context=local-ci-quick _record="$_records/quick/$_sha"
    _description="quick $_description"
  fi
  # First line is the verdict the hook reads; the second says what it did not cover.
  printf '%s\n%s\n' "$_result" "$_description" >"$_record"
  # GitHub only takes a status for a commit it has, and descriptions of 140 characters.
  gh api "repos/{owner}/{repo}/statuses/$_sha" -f context=$_context -f state=$_state \
    -f description="${_description:0:140}" >/dev/null 2>&1 ||
    echo "note: status not posted (push the commit, then run again)"
  echo "recorded $_description for $_sha"
else
  echo "not recorded: commit your changes first"
fi
exit $_failed
