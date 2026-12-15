#!/usr/bin/env bash
# The only way a pull request gets into dev (ecosystem plan §18.5). It never merges into main:
# release.sh does that, and in a repo without a dev branch the owner does. The same file in
# every repo; change it in spodeian-core's shared/ folder.
#
#   bash tools/merge.sh <PR>    with the PR's branch checked out and pushed
#
# It takes the repo's merge lock, merges current dev into the branch, runs the quick checks,
# posts the result and merges exactly the commit it checked. A PR that says it needs a
# review also needs the line "Reviewed <commit>: pass" from the owner, a member or a
# collaborator, and nothing changed after that commit except what merging dev brings.
set -euo pipefail
pr=${1:?usage: bash tools/merge.sh <PR>}
cd "$(git rev-parse --show-toplevel)"
die() { echo "merge: $1" >&2; exit 1; }
field() { gh pr view "$pr" --json "$1" --jq ".$1" | tr -d '\r'; }

mergeable() {
  [ "$(field state)" = OPEN ] || die "#$pr is not open"
  [ "$(field isDraft)" = false ] || die "#$pr is a draft"
}
mergeable
base=$(field baseRefName) branch=$(field headRefName) title=$(field title)
# A fork's branch name is someone else's choice (it can be "dev"), and this script pushes it.
[ "$(field isCrossRepository)" = false ] || die "#$pr comes from a fork; move it to a branch here first"
[ "$branch" != dev ] && [ "$branch" != main ] || die "$branch is not a feature branch"
git fetch -q origin
[ "$base" = dev ] || die "#$pr targets $base, not dev; only the owner merges into anything else"
# The base's copy of this script judges the PR, so an edit to a check below does not loosen it
# for its own PR. A rewrite that drops these lines is not stopped here: review catches that.
if [ -z "${MERGE_FROM_BASE:-}" ] && git cat-file -e "origin/$base:tools/merge.sh" 2>/dev/null; then
  MERGE_FROM_BASE=1 exec bash <(git show "origin/$base:tools/merge.sh" | tr -d '\r') "$pr"
fi
unset MERGE_FROM_BASE # or test-merge.sh, run by the checks, would skip the step above
[[ $title =~ ^(feat|fix|perf|refactor|test|docs|ci|build|chore|revert)(\([^\)]*\))?!?:\ .+ ]] && [ ${#title} -le 72 ] ||
  die "the title must be 'type(scope): subject', 72 characters at most (plan §18.3)"

# The text under a template heading, without the template's comments.
body=$(field body)
section() {
  printf '%s\n' "$body" | awk '{ # drop comments, which may run over several lines
      out = ""
      while (length($0)) {
        if (c) { i = index($0, "-->"); if (!i) break; $0 = substr($0, i + 3); c = 0 }
        else { i = index($0, "<!--"); if (!i) { out = out $0; break }
               out = out substr($0, 1, i - 1); $0 = substr($0, i + 4); c = 1 }
      }
      print out }' |
    awk -v h="## $1" '$0 == h { on = 1; next } /^## / { on = 0 } on && NF'
}
for heading in "What and why" "Risk and undo" "Not checked" "Deploys" "Review needed"; do
  [ -n "$(section "$heading")" ] || die "fill in '## $heading' in the description"
done
review=$(section "Review needed" | head -1 | tr 'A-Z' 'a-z')
case ${review%%[^a-z]*} in yes | no) ;; *) die "'## Review needed' must start with yes or no" ;; esac
# A change to the checks themselves is reviewed whatever the description says. A core bump
# carries files that were reviewed in core.
if [[ $branch != bump/spodeian-core-* ]] && ! git diff --quiet "origin/$base...HEAD" -- \
  tools/merge.sh tools/local-ci.sh tools/coverage.sh tools/release.sh tools/shared.sh tools/ci-steps.sh \
  'tools/test-*.sh' tools/repo.toml tools/shared.sums .githooks .cargo rust-toolchain.toml deny.toml \
  clippy.toml .config/nextest.toml; then
  [[ $review == yes* ]] || die "it changes the checks, so '## Review needed' must be yes"
fi

[ "$(git branch --show-current)" = "$branch" ] || die "check out $branch first"
[ -z "$(git status --porcelain)" ] || die "commit or remove your changes first"
[ "$(git rev-parse HEAD)" = "$(field headRefOid)" ] || die "$branch and the PR differ; push or pull first"

# One merge at a time, across every worktree of this clone.
lock="$(git rev-parse --git-common-dir)/merge.lock" told=0
until mkdir "$lock" 2>/dev/null; do
  owner=$(cat "$lock/pid" 2>/dev/null || true)
  if [ -n "$owner" ] && ! kill -0 "$owner" 2>/dev/null && mkdir "$lock.break" 2>/dev/null; then
    # One waiter at a time removes a dead owner's lock, after looking again.
    [ "$(cat "$lock/pid" 2>/dev/null || true)" != "$owner" ] || rm -rf "$lock"
    rmdir "$lock.break"
    continue
  fi
  [ $told = 1 ] || echo "merge: waiting for another merge in this repo (remove $lock and $lock.break if none is running)"
  told=1
  sleep "${MERGE_POLL:-5}"
done
trap 'rm -rf "$lock"' EXIT
echo $$ >"$lock/pid"

git fetch -q origin
decision=$(field reviewDecision)
[ "$decision" != CHANGES_REQUESTED ] || die "a reviewer requested changes"
verdict=$(gh pr view "$pr" --json comments --jq '.comments[] | .authorAssociation as $a
    | .body | split("\n")[] | select(startswith("Reviewed ")) | $a + " " + .' |
  tr -d '\r' | sed -nE 's/^(OWNER|MEMBER|COLLABORATOR) Reviewed ([0-9a-f]{7,40}): (pass|changes needed)[[:space:]]*$/\2 \3/p' |
  tail -1)
case $verdict in
  *" changes needed") die "the latest review asks for changes" ;;
esac
if [[ $review == yes* ]]; then
  [ -n "$verdict" ] || die "no review yet: a comment must end 'Reviewed <commit>: pass'"
  reviewed=$(git rev-parse -q --verify "${verdict%% *}^{commit}") &&
    git merge-base --is-ancestor "$reviewed" HEAD || die "the reviewed commit is not on this branch"
  # Trees, not commits: a merge commit can carry hand edits.
  [ "$(git merge-tree --write-tree "$reviewed" "origin/$base")" = "$(git merge-tree --write-tree HEAD "origin/$base")" ] ||
    die "the branch changed after the review; ask for another look"
fi

if ! git merge-base --is-ancestor "origin/$base" HEAD; then
  git merge -q --no-edit "origin/$base" || { git merge --abort; die "merging $base conflicts; resolve it on the branch"; }
fi
git push -q origin "HEAD:refs/heads/$branch"
head=$(git rev-parse HEAD)
bash tools/local-ci.sh --quick || die "the checks failed; nothing was merged"
records="$(git rev-parse --git-common-dir)/local-ci"
result=
for record in "$records/quick/$head" "$records/$head"; do
  [ -f "$record" ] && [ "$(head -1 "$record")" = pass ] && result=$(sed -n 2p "$record") && break
done
[ -n "$result" ] || die "no passing result was recorded for $head"
[ "$(git rev-parse HEAD)" = "$head" ] || die "the branch moved while the checks ran"
git fetch -q origin
git merge-base --is-ancestor "origin/$base" "$head" || die "$base moved during the checks; run this again"
# The PR can change on GitHub while the checks run, and the merge below does not look at it.
mergeable
[ "$(field headRefOid)" = "$head" ] || die "#$pr has other commits than the ones checked"
[ "$(field baseRefName)" = "$base" ] || die "#$pr no longer targets $base"

gh pr comment "$pr" --body "\`bash tools/local-ci.sh --quick\` on \`$head\`: $result" >/dev/null
# This names the branch, where `gh pr merge` would use whatever base the PR has by now. GitHub
# marks the PR merged once its commit is in its base.
gh api "repos/{owner}/{repo}/merges" -f base="$base" -f head="$head" \
  -f commit_message="Merge pull request #$pr from $branch

$title" --silent
echo "merge: #$pr is in $base at $head"
