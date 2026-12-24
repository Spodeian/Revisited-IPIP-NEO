#!/usr/bin/env bash
# Runs this repo's checks (tools/ci-steps.sh), records pass or fail for the commit and posts
# a commit status. The same file in every repo (ecosystem plan §11.4).
#
#   bash tools/local-ci.sh --quick   before merging into dev: leaves out the slow steps, and
#                                    checks only the changed crates and what depends on them;
#                                    builds nothing if only text changed
#     --with "step name"             runs that slow step too
#   bash tools/local-ci.sh           everything; the only result that lets a commit reach main
#
# A result is recorded only for a clean working tree, because otherwise it would not describe
# the commit. Each step that passes is also remembered for the tree it ran on, so a full run
# after a quick one, a retry after a failure, or a run on a merge commit with the same files
# repeats only what has not passed yet. Records live in .git, shared by all worktrees; logs
# are per worktree. Several runs may go at once: see _take_slot. A committed change is checked
# in a folder that stays built, not in yours: see _use_warm_folder.
set -u
cd "$(git rev-parse --show-toplevel)" || exit 2
# Every repo's dev profile says the same, so checks and everyday builds share their output.
export CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_PROFILE_TEST_DEBUG=line-tables-only
# sccache saved no time here when measured (its cached builds took as long), and it breaks the C
# builds of crates such as mimalloc on Windows.
export RUSTC_WRAPPER=""
# Without a wrapper, incremental builds are what make rebuilding one changed crate quick; a
# global cargo config may have turned them off for sccache's sake.
export CARGO_INCREMENTAL=1 CARGO_PROFILE_DEV_INCREMENTAL=true CARGO_PROFILE_TEST_INCREMENTAL=true
# rust-lld links much faster than link.exe; rustc finds its own copy by this name. Everyday
# builds need the same value in a cargo config, because cargo rebuilds everything, dependencies
# included, each time the linker setting changes.
_lld="$(rustc --print sysroot 2>/dev/null)/lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe"
[ ! -f "$_lld" ] || export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=rust-lld.exe
_args=("$@")
_quick=0 _with= _slow=
_with_names=()
while [ $# -gt 0 ]; do
  case $1 in
    --quick) _quick=1 ;;
    --with) [ $# -ge 2 ] || { echo "local-ci: --with needs a step name" >&2; exit 2; }
      _with+="|$2|"; _with_names+=("$2"); shift ;;
    *) echo 'usage: bash tools/local-ci.sh [--quick [--with "step name"]...]' >&2; exit 2 ;;
  esac
  shift
done
# A build that fills the disk fails in confusing ways and can corrupt what it was writing.
_free=${LOCAL_CI_FREE_KB:-$(df -Pk . | awk 'NR == 2 { print $4 }')}
case $_free in *[!0-9]*) _free=0 ;; esac
if [ "${_free:-0}" -lt 15728640 ]; then
  echo "local-ci: less than 15 GB free; make room first" >&2
  exit 2
fi
[ "$_free" -ge 31457280 ] || echo "note: less than 30 GB free"
_records="$(cd "$(git rev-parse --git-common-dir)" && pwd)/local-ci"
LOG=${LOG:-$(git rev-parse --absolute-git-dir)/local-ci/logs}
mkdir -p "$LOG" "$_records/steps" "$_records/quick"
find "$_records/steps" -type f -mtime +14 -delete
_failed=0
_paths= # set by reads
_skipped=()
_gaps=()
_later=()

# --- Sharing the machine ---------------------------------------------------------------
# At most LOCAL_CI_SLOTS runs (default 2) build at the same time on this machine, whatever
# repo or agent they belong to; others wait. Runs share the cores evenly, and each slot has
# its own port for browser tests ($E2E_PORT), so one run can never test another's site.
_slots=${LOCAL_CI_SLOT_DIR:-$HOME/.cache/local-ci/slots}
_slot=
_held=() # locks to give back at the end
trap '[ ${#_held[@]} = 0 ] || rm -rf "${_held[@]}"' EXIT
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
        _held+=("$_slots/$i")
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
  local runs=0 slot
  # A killed run leaves its slot behind: it must not go on holding half the machine.
  for slot in "$_slots"/*/; do [ ! -d "$slot" ] || ! _holder_alive "$slot" || runs=$((runs + 1)); done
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
#                           test in one step. A quick run leaves out cargo fmt, clippy, check
#                           and test, and run_tests, when only text changed
#   fresh name command...   a check whose answer changes without the files changing (security
#                           advisories, comparison with main), so a past pass is not reused
#   slow step|fresh ...     left out of a --quick run
#   reads "paths" step ...  the step reads nothing else in the repo, so only a change to one of
#                           these files or folders makes it run again. For a command only: for a
#                           shell function every file counts, as without it
#   skip name reason        cannot run on this operating system
#   gap name reason         could run here but is not set up; tools/release.sh refuses it unless
#                           tools/repo.toml lists it
#   missing name tool       a required tool is not installed: that is a failure
_run() { # reusable? name command...
  local reuse=$1 name=$2 log key start=$SECONDS inputs=$_inputs clean=$_was_clean
  shift 2
  # A function's result also depends on its own text and on what it calls, such as in_scope.
  if [ -n "$_paths" ] && [ "$(type -t "$1")" != function ]; then
    inputs=$(git ls-tree -r HEAD -- $_paths; echo "$_rustc")
    [ -n "$(git status --porcelain --untracked-files=all -- $_paths)" ] || clean=1
  fi
  if [ $_text_only = 1 ] && [ "$reuse" = 1 ]; then
    case "$1 ${2:-}" in
      "run_tests "* | "cargo fmt" | "cargo clippy" | "cargo check" | "cargo test")
        skip "$name" "only text changed"
        return ;;
    esac
  fi
  log="$LOG/$(printf '%s' "$name" | tr -c 'A-Za-z0-9' '_').log"
  # The coverage gate also depends on the base, which says which lines count as changed.
  key=$({ printf '%s\n' "$inputs" "$name" "$@"; [ "$1" != run_tests ] || echo "$_base"; } | git hash-object --stdin)
  if [ "$reuse" = 1 ] && [ $clean = 1 ] && [ -f "$_records/steps/$key" ]; then
    echo "KEEP $name (already passed on these files)"
    return
  fi
  _take_slot
  _share_cores
  start=$SECONDS
  local ok=0
  "$@" >"$log" 2>&1 && ok=1
  # Running out of memory leaves a half-written library that the next crate rejects as "not in
  # rlib format": that says nothing about the code, so try once more with half the jobs.
  if [ $ok = 0 ] && grep -qE 'memory allocation of [0-9]+ bytes failed|out of memory|required to be available in rlib format' "$log"; then
    export CARGO_BUILD_JOBS=$((CARGO_BUILD_JOBS > 1 ? CARGO_BUILD_JOBS / 2 : 1))
    export NEXTEST_TEST_THREADS=$CARGO_BUILD_JOBS
    mv "$log" "$log.oom"
    echo "RETRY $name (out of memory, see $log.oom; now $CARGO_BUILD_JOBS jobs)"
    "$@" >"$log" 2>&1 && ok=1
  fi
  # What each step cost, across runs and worktrees: shows which one to make faster next.
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$(date +%FT%T)" "${_sha:0:7}" "$([ $_quick = 1 ] && echo quick || echo full)" \
    "$((SECONDS - start))" "$([ $ok = 1 ] && echo pass || echo fail)" "$name" >>"$_records/times.tsv"
  if [ $ok = 1 ]; then
    echo "PASS $name ($((SECONDS - start))s)"
    [ "$reuse" = 1 ] && _unchanged && : >"$_records/steps/$key"
  else
    echo "FAIL $name ($((SECONDS - start))s, see $log)"
    _failed=1
  fi
}
step() { _run 1 "$@"; }
fresh() { _run 0 "$@"; }
reads() { # paths, step...
  local path _paths=$1
  shift
  # A path that is gone or misspelt can't vouch for anything: then every file counts.
  for path in $_paths; do [ -n "$(git ls-tree HEAD -- "$path")" ] || _paths=; done
  "$@"
}
slow() {
  _slow+="|$2|"
  if [ $_quick = 1 ] && [[ $_with != *"|$2|"* ]]; then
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

# --- The folder that stays built -------------------------------------------------------
# A new worktree compiles every dependency before its first check, which takes far longer than
# the tests do. So where there is a _worktrees folder beside or above the main checkout, a commit
# is checked in _worktrees/<repo>--local-ci: one folder per repo, switched to the commit, where
# only what differs from the last check is compiled. It belongs to this script, which discards
# any change made there. Uncommitted work, Actions and a run inside another run stay in place.
# Don't share a target folder between checkouts instead: cargo goes by file dates, so it can
# take an older file it never built for one that has passed.
# Makes the folder match a fresh checkout of $_sha, apart from what cargo reuses: anything else
# left by another commit, ignored files included, could make this one pass.
# shortcut: cargo does not notice that a file was deleted from a folder a build script reads
# without declaring it; have such a script print rerun-if-changed for the folder.
_clean_switch() { # folder, its git directory
  rm -f "$2/index.lock" # left by a killed run; no other is here, as we hold the lock
  # Git does not rewrite unchanged files when only their line-ending rules change.
  git -C "$1" diff --quiet HEAD "$_sha" -- ':(glob)**/.gitattributes' ||
    git -C "$1" read-tree --empty || return
  # longpaths: builds nest deeply, and Windows git fails on paths over 260 characters without it.
  # MSYS_NO_PATHCONV: Git Bash would turn /target/ into a Windows path.
  git -C "$1" checkout -q --force --detach "$_sha" || return
  # Every workspace's target, such as a fixture site's own, if the commit ignores it and has no
  # files in it. A name git would read as a pattern, or a link, is not worth the care it needs.
  local crate kept=(-e /target/) targets=(target)
  while IFS= read -r crate; do
    crate=${crate%Cargo.toml}target
    case $crate in target | *[][*?\\]*) continue ;; esac
    [ -d "$1/$crate" ] && [ ! -L "$1/$crate" ] && git -C "$1" check-ignore -q "$crate/" &&
      [ -z "$(git -C "$1" ls-files -- "$crate")" ] || continue
    kept+=(-e "/$crate/") targets+=("$crate")
  done < <(git -C "$1" ls-files -- Cargo.toml '*/Cargo.toml')
  MSYS_NO_PATHCONV=1 git -C "$1" -c core.longpaths=true clean -qffdx "${kept[@]}" || return
  for crate in "${targets[@]}"; do
    [ -d "$1/$crate" ] || continue
    # In target too: tests and site builds write there. Cargo puts finished programs back itself.
    rm -rf "$1/$crate/site" "$1/$crate/tmp" &&
      find "$1/$crate" -type d \( -name .fingerprint -o -name build -o -name deps -o -name examples \
        -o -name incremental \) -prune -o ! -type d -exec rm -f {} + || return
  done
}
_use_warm_folder() {
  local main home dir lock own told=0
  [ -z "${GITHUB_ACTIONS:-}${LOCAL_CI_SLOT:-}" ] || return 0
  # A git hook sets GIT_DIR and others, which would aim the commands below at the caller's files.
  unset $(git rev-parse --local-env-vars)
  main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
  home=$(dirname "$main")
  until [ -d "$home/_worktrees" ]; do
    [ "$home" != "$(dirname "$home")" ] || return 0
    home=$(dirname "$home")
  done
  dir="$home/_worktrees/$(basename "$main" | tr ' ' '-')--local-ci"
  if [ $_was_clean = 0 ]; then
    echo "note: checking here because of uncommitted changes; a commit is checked in $dir, which stays built"
    return
  fi
  lock="$_records/checks.lock"
  until mkdir "$lock" 2>/dev/null; do
    [ "$(cat "$lock/pid" 2>/dev/null)" != $$ ] || break # taken before the exec below
    _holder_alive "$lock" || { rm -rf "$lock"; continue; }
    [ $told = 1 ] || echo "waiting: another check of this repo is running in $dir"
    told=1
    sleep "${LOCAL_CI_POLL:-5}"
  done
  echo $$ >"$lock/pid"
  _held+=("$lock")
  [ ! . -ef "$dir" ] || return 0
  # -f: the folder may have been deleted by hand, and git still lists it.
  [ -e "$dir" ] || { git worktree add -q -f --detach "$dir" "$_sha" &&
    touch "$(git -C "$dir" rev-parse --absolute-git-dir)/local-ci-owned"; }
  own=$(git -C "$dir" rev-parse --absolute-git-dir 2>/dev/null)
  # Everything in the folder is about to be discarded, so it must be one this script made, for
  # this clone, with nobody's branch checked out.
  if [ -f "$own/local-ci-owned" ] && ! git -C "$dir" symbolic-ref -q HEAD >/dev/null &&
    [ "$(git -C "$dir" rev-parse --show-toplevel)" -ef "$dir" ] &&
    [ "$(cd "$dir" && cd "$(git rev-parse --git-common-dir)" && pwd)/local-ci" = "$_records" ] &&
    _clean_switch "$dir" "$own"; then
    echo "checking in $dir"
    cd "$dir" && exec bash tools/local-ci.sh ${_args[@]+"${_args[@]}"}
  fi
  echo "note: could not use $dir, so checking here"
}
_use_warm_folder

# --- What a quick run covers -----------------------------------------------------------
# PKGS is what ci-steps.sh passes to cargo: the changed crates and everything that depends
# on them, or the whole workspace. in_scope <package> asks about one of them.
_base=$(git merge-base HEAD origin/dev 2>/dev/null || git merge-base HEAD origin/main 2>/dev/null || true)
PKGS=(--workspace) _narrowed=0 _text_only=0
in_scope() { [ $_narrowed = 0 ] || [[ " ${PKGS[*]} " == *" -p $1 "* ]]; }
# Text is not code, but code may include it or a test may read it: the .rs files that name a
# changed text file, or its folder, count as changed in its place. Comments don't, apart from an
# include in a doc test.
# shortcut: a name built from pieces and a walk over the top folder are missed, until a full run.
_text_to_code() { # reads file names
  local file names
  while IFS= read -r file; do
    names=(-e "${file##*/}")
    case $file in
      "") continue ;;
      *.rs | *.toml) echo "$file"; continue ;;
      docs/* | .github/*) names+=(-e "${file%%/*}/" -e "${file%%/*}\"") ;;
      */*) echo "$file"; continue ;;
      *.md | LICENSE*) ;;
      *) echo "$file"; continue ;;
    esac
    # -i: file names ignore case on Windows and macOS.
    git grep --untracked -inF "${names[@]}" -- '*.rs' |
      sed -E '/^[^:]*:[0-9]+:[[:space:]]*\/\//{/include_/!d;}; s/:.*//'
  done | sort -u
}
_narrow() {
  local file dir name names= found changed seen=$'\n'
  [ $_quick = 1 ] && [ -n "$_base" ] || return 0
  changed=$(git diff --no-renames --name-only "$_base"; git ls-files --others --exclude-standard)
  [ -n "$changed" ] || return 0
  changed=$(_text_to_code <<<"$changed")
  # A step asked for with --with is meant to run, so then everything is covered.
  if [ -z "$changed" ] && [ -z "$_with" ]; then
    _text_only=1 _narrowed=1
    echo "only text changed"
    return
  fi
  while IFS= read -r file; do
    case $file in
      "") continue ;;
      fixtures/*/*) continue ;; # a fixture site is outside the workspace, built by its own slow step
      tools/* | .cargo/* | vendor/* | fixtures/* | Cargo.toml | Cargo.lock | rust-toolchain*) return 0 ;;
    esac
    dir=$(dirname "$file")
    while [ "$dir" != . ] && ! grep -q '^\[package\]' "$dir/Cargo.toml" 2>/dev/null; do dir=$(dirname "$dir"); done
    [ "$dir" != . ] || return 0
    # cargo tree takes seconds, so ask once per crate, not once per file.
    [[ $seen != *$'\n'"$dir"$'\n'* ]] || continue
    seen+="$dir"$'\n'
    name=$(sed -nE '/^name[[:space:]]*=/{s/.*"(.*)".*/\1/p;q}' "$dir/Cargo.toml")
    [ -n "$name" ] || return 0
    # Members are the lines that carry a path; a crate cargo does not know means everything.
    found=$(cargo tree --workspace --all-features --invert "$name" --edges normal,build,dev --target all --prefix none 2>/dev/null) ||
      return 0
    found=$(grep -E '\(([A-Za-z]:)?[\\/]' <<<"$found" | cut -d' ' -f1) || return 0
    names+="$found"$'\n'
  done <<<"$changed"
  [ -n "$names" ] || return 0
  PKGS=()
  while IFS= read -r name; do [ -z "$name" ] || PKGS+=(-p "$name"); done < <(printf '%s' "$names" | LC_ALL=C sort -u)
  _narrowed=1
  echo "only: ${PKGS[*]}"
}
_narrow

# The "tests" step: run once, with coverage where the repo has settings for it (plan §18.9).
run_tests() {
  # The changed crates may have no tests; coverage.sh still names changed lines that need one.
  [ $_narrowed = 0 ] || set -- "$@" --no-tests=pass
  if [ ! -f tools/repo.toml ]; then
    cargo nextest run "${PKGS[@]}" "$@"
  elif [ $_quick = 1 ] && [ -n "$_base" ] && [ "$(bash tools/coverage.sh judged "$_base")" = no ]; then
    # Measuring rebuilds everything, and no changed line has a figure to meet.
    cargo nextest run "${PKGS[@]}" "$@"
  elif command -v cargo-llvm-cov >/dev/null; then
    local lcov="$LOG/lcov.info"
    bash tools/coverage.sh clean "${CARGO_TARGET_DIR:-target}" || return 1
    cargo llvm-cov nextest "${PKGS[@]}" --lcov --output-path "$lcov" "$@" || return 1
    [ -z "$_base" ] || bash tools/coverage.sh gate "$lcov" "$_base" || return 1
    # Only a full run measures the whole repo, so only it can judge the total.
    [ $_quick = 1 ] || bash tools/coverage.sh total "$lcov"
  else
    echo "install cargo-llvm-cov to measure coverage"
    return 1
  fi
}

# What a step's result depends on: the files, apart from the changelog, and Cargo.lock by itself
# for a repo that does not commit it, and the crates covered, so a narrowed pass never counts for
# all. docs/ and .github/ count, because a step may read them (a repo's file size check does).
_rustc=$(rustc -vV 2>/dev/null)
_inputs=$(git ls-tree -r HEAD | grep -vE $'\tCHANGELOG\\.md$' | git hash-object --stdin
  echo "$_rustc"
  [ ! -f Cargo.lock ] || git hash-object Cargo.lock
  echo "${PKGS[*]} $_text_only")

# Shared files (core's shared/ folder) are changed there, not here.
shared_unchanged() {
  local sum file status=0
  while read -r sum file; do
    [ "$(tr -d '\r' <"$file" | git hash-object --stdin)" = "$sum" ] ||
      { echo "$file was edited here; change it in spodeian-core's shared/ folder"; status=1; }
  done < <(tr -d '\r' <tools/shared.sums)
  return $status
}
[ ! -f tools/shared.sums ] || fresh "shared files" shared_unchanged

# Expiring advisory/licence ignores in deny.toml carry "review by YYYY-MM-DD" (plan Z1a).
deny_expiry_ok() {
  local today status=0 line date
  today=$(date +%F)
  while IFS= read -r line; do
    date=$(printf '%s\n' "$line" | sed -n 's/.*review by \([0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]\).*/\1/p')
    if [ -n "$date" ] && [[ "$date" < "$today" ]]; then
      echo "deny.toml ignore expired ($date < $today): $line"
      status=1
    fi
  done < <(tr -d '\r' <deny.toml | grep -v '^[[:space:]]*#' | grep -E 'review by [0-9]{4}-[0-9]{2}-[0-9]{2}' || true)
  return $status
}
[ ! -f deny.toml ] || fresh "deny ignore expiry" deny_expiry_ok

[ ! -f tools/repo.toml ] || fresh "repo settings" bash tools/coverage.sh check

. tools/ci-steps.sh
for _name in ${_with_names[@]+"${_with_names[@]}"}; do
  [[ $_slow == *"|$_name|"* ]] || { echo "FAIL no slow step is called \"$_name\""; _failed=1; }
done

if [ $_failed = 0 ]; then _result=pass _state=success; else _result=fail _state=failure; fi
if _unchanged; then
  _list() { printf '; %s: %s' "$1" "$(shift; printf '%s, ' "$@" | sed 's/, $//')"; }
  _description=$_result
  [ ${#_gaps[@]} = 0 ] || _description+=$(_list "not set up" "${_gaps[@]}")
  [ ${#_skipped[@]} = 0 ] || _description+=$(_list skipped "${_skipped[@]}")
  # A quick run must never satisfy the hook or the status that guards main.
  _context=local-ci _record="$_records/$_sha"
  if [ ${#_later[@]} -gt 0 ] || [ $_narrowed = 1 ]; then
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
