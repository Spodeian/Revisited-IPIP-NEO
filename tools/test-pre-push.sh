#!/usr/bin/env bash
# Self-check of the runner and hook in a throwaway repository: bash tools/test-pre-push.sh
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
export LOCAL_CI_SLOT_DIR="$tmp-slots" LOCAL_CI_POLL=1
trap 'rm -rf "$tmp" "$tmp-slots"' EXIT
cd "$tmp"
git init -q .
git config core.autocrlf false
git config user.name test && git config user.email test@users.noreply.github.com
mkdir -p tools .githooks
cp "$here/tools/local-ci.sh" tools/
cp "$here/.githooks/pre-push" .githooks/
git config status.showUntrackedFiles no # the runner must not rely on this
echo 'step "outcome" test ! -f broken' >tools/ci-steps.sh
commit() { git add -A && git commit -qm "$1" && git rev-parse HEAD; }
push_ref() { echo "ref $1 $2 0" | bash .githooks/pre-push >/dev/null 2>&1; }
push() { push_ref "$1" "refs/heads/$2"; }
expect() { # wanted exit status, description, command...
  local want=$1 what=$2 got=0
  shift 2
  "$@" || got=1
  [ $got = "$want" ] || { echo "FAILED: $what"; exit 1; }
}
good=$(commit good)
expect 0 "a passing commit may reach main (checks run by the hook)" push "$good" main
touch broken
bad=$(commit bad)
expect 1 "a failing commit may not reach main" push "$bad" main
expect 0 "dev is never held up" push "$bad" dev
expect 0 "the passing record still counts" push "$good" main
rm broken
echo one >tool.txt
echo "$(git hash-object tool.txt) tool.txt" >tools/shared.sums
printf 'one\r\n' >tool.txt # line endings do not count
commit shared >/dev/null
expect 0 "an unchanged shared file passes" bash tools/local-ci.sh >/dev/null
echo two >tool.txt
commit edited >/dev/null
expect 1 "an edited shared file fails the checks" bash tools/local-ci.sh >/dev/null
rm tool.txt
commit deleted >/dev/null
expect 1 "a deleted shared file fails the checks" bash tools/local-ci.sh >/dev/null 2>&1
rm tools/shared.sums
unchecked=$(commit fixed)
git checkout -q "$good"
expect 1 "an unchecked commit that is not checked out is refused" push "$unchecked" main
git checkout -q "$unchecked"
touch dirty
expect 1 "no record is made from a dirty tree" push "$unchecked" main
git tag -a v1.0.0 -m release "$bad"
expect 1 "a failing commit may not be tagged as a release" push_ref "$(git rev-parse v1.0.0)" refs/tags/v1.0.0
git tag -a v0.9.0 -m release "$good"
expect 0 "an annotated tag on a passing commit may" push_ref "$(git rev-parse v0.9.0)" refs/tags/v0.9.0
expect 0 "other tags are not held up" push_ref "$bad" refs/tags/scratch

# Quick runs, and reuse of a step's pass on the same files.

git checkout -qf "$good"
cat >tools/ci-steps.sh <<'STEPS'
step "counted" bash -c 'echo x >>"$(git rev-parse --git-common-dir)/runs"'
fresh "always" bash -c 'echo x >>"$(git rev-parse --git-common-dir)/fresh-runs"'
slow step "late" test ! -f broken
STEPS
rm -f dirty
tiered=$(commit tiered)
ran() { wc -l <".git/$1" | tr -d ' '; }
expect 0 "a quick run passes" bash -c 'bash tools/local-ci.sh --quick >/dev/null'
[ ! -f ".git/local-ci/$tiered" ] || { echo "FAILED: a quick run left a full record"; exit 1; }
expect 0 "the hook finishes what the quick run left out" push "$tiered" main
[ "$(ran runs)" = 1 ] || { echo "FAILED: a passed step ran again"; exit 1; }
[ "$(ran fresh-runs)" = 2 ] || { echo "FAILED: a fresh step was reused"; exit 1; }
git commit -q --allow-empty -m same-files
expect 0 "a new commit with the same files passes" push "$(git rev-parse HEAD)" main
[ "$(ran runs)" = 1 ] || { echo "FAILED: the same files were checked twice"; exit 1; }
touch dirty
bash tools/local-ci.sh >/dev/null || true
[ "$(ran runs)" = 2 ] || { echo "FAILED: a dirty tree reused a past pass"; exit 1; }
rm dirty

# Slots: a second run waits for the first, and a dead run's slot is reclaimed.
echo 'step "nap" sleep 3' >tools/ci-steps.sh
napping=$(commit nap)
git worktree add -q ../"$(basename "$tmp")-wt" "$napping"
trap 'rm -rf "$tmp" "$tmp-wt" "$tmp-slots"' EXIT
mkdir -p "$tmp-slots/1" && echo 999999 >"$tmp-slots/1/pid"
start=$SECONDS
LOCAL_CI_SLOTS=1 bash tools/local-ci.sh >/dev/null &
(cd "$tmp-wt" && LOCAL_CI_SLOTS=1 bash tools/local-ci.sh >/dev/null)
wait
[ $((SECONDS - start)) -ge 6 ] || { echo "FAILED: two runs shared one slot"; exit 1; }
[ -z "$(ls "$tmp-slots")" ] || { echo "FAILED: a slot was left behind"; exit 1; }
git worktree remove --force "$tmp-wt"

git checkout -qf "$unchecked"
expect 1 "main may not be deleted" push 0000000000000000000000000000000000000000 main
# Little free memory means fewer build jobs: 4 GB fits two.
printf 'MemFree: 4194304 kB\nSwapFree: 0 kB\n' >"$tmp-slots/meminfo"
echo 'step "jobs" bash -c "[ \$CARGO_BUILD_JOBS -le 2 ]"' >tools/ci-steps.sh
expect 0 "build jobs follow free memory" env LOCAL_CI_MEMINFO="$tmp-slots/meminfo" bash tools/local-ci.sh --quick
rm "$tmp-slots/meminfo"
echo "pre-push: all cases pass"

# tools/release.sh, where there is one (a repo without a dev branch has none), with a local origin
# and a stand-in gh that records what it was asked to do.
[ -f "$here/tools/release.sh" ] || exit 0
cp "$here/tools/release.sh" tools/
mkdir bin
printf '#!/bin/sh\necho "$*" >>"%s-gh"\n' "$tmp" >bin/gh
chmod +x bin/gh
echo bin >.git/info/exclude
git init -q --bare "$tmp-origin"
trap 'rm -rf "$tmp" "$tmp-wt" "$tmp-slots" "$tmp-origin" "$tmp-gh"' EXIT
git remote add origin "$tmp-origin"
git checkout -qf -b main "$good" && git push -q --no-verify origin main
git checkout -qf -b dev
release() { PATH="$tmp/bin:$PATH" bash tools/release.sh "$@" >/dev/null 2>&1; }
merged() { grep -q "pr merge dev --merge --match-head-commit $(git rev-parse HEAD)" "$tmp-gh"; }
printf 'step "ok" true\ngap "browser" "no driver"\n' >tools/ci-steps.sh
commit work >/dev/null
expect 1 "unpushed work is not released" release
git push -q origin dev
expect 1 "a gap stops a release" release
cp "$here/tools/coverage.sh" tools/ # checks repo.toml once there is one
gap_listed() { # check, review date
  printf '[[gap]]\ncheck = "%s"\nreason = "none here"\nreview = "%s"\n' "$1" "$2" >tools/repo.toml
  commit "listed $1 $2" >/dev/null && git push -q origin dev
}
gap_listed other 2999-01-01
expect 1 "another check's listing does not cover it" release
gap_listed browser 2000-01-01
expect 1 "a gap past its review date stops a release" release
gap_listed browser soon
expect 1 "a gap without a readable review date stops a release" release
if merged; then echo "FAILED: merged despite a refusal"; exit 1; fi
gap_listed browser 2999-01-01
expect 0 "a gap listed in date does not" release
expect 0 "the checked commit is the one merged" merged
echo 'step "no" false' >tools/ci-steps.sh
commit red >/dev/null && git push -q origin dev
expect 1 "a failing dev is not released" release
echo 'step "ok" true' >tools/ci-steps.sh
commit green >/dev/null && git push -q origin dev
git checkout -q main && echo hotfix >hotfix && commit hotfix >/dev/null && git push -q --no-verify origin main
git checkout -q dev
expect 1 "main has changes dev lacks" release
git merge -q -m back main && git push -q origin dev
expect 0 "until dev takes them" release
echo "release: all cases pass"

# Only in spodeian-core: the hook that projects get, with a stand-in cargo.
[ -f "$here/crates/spodeian-site/templates/pre-push" ] || exit 0
mkdir -p bin target/ci
printf '#!/bin/sh\necho "pass e2e" >"target/ci/$(git rev-parse HEAD)"\n' >bin/cargo
chmod +x bin/cargo
PATH="$tmp/bin:$PATH"
git checkout -qf "$unchecked"
cp "$here/crates/spodeian-site/templates/pre-push" .githooks/
expect 0 "a project push to main runs the checks" push "$unchecked" main
echo pass >"target/ci/$good"
expect 1 "a project record without e2e is not enough" push "$good" main
expect 0 "project dev is never held up" push "$good" dev
echo "project pre-push: all cases pass"
