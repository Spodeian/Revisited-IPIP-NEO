#!/usr/bin/env bash
# Merges dev into main, and only if what lands on main is exactly what passed the full checks.
# The same file in every repo with a dev branch (ecosystem plan §11.4). The user runs it.
#
#   bash tools/release.sh
#
# A check this machine can't run (a gap) stops the release unless tools/repo.toml lists it with a
# reason and a review date that has not passed (ecosystem plan §18.6):
#
#   [[gap]]
#   check = "android check"
#   reason = "no Android NDK on this machine"
#   review = "2027-03-18"
#
# A merge made on GitHub never runs the pre-push hook, and a private repo cannot require a
# status, so this is what keeps main passing there. It never deletes dev.
set -eu
cd "$(git rev-parse --show-toplevel)"
die() { echo "release refused: $*" >&2; exit 1; }
[ $# = 0 ] || { echo "usage: bash tools/release.sh" >&2; exit 2; }
[ "$(git branch --show-current)" = dev ] || die "check out dev"
[ -z "$(git status --porcelain --untracked-files=all)" ] || die "commit your changes first"
head=$(git rev-parse HEAD)
same_as_merged() {
  git fetch -q origin dev main
  [ "$head" = "$(git rev-parse origin/dev)" ] || die "dev differs from origin/dev"
  # Otherwise the merge would put files on main that nothing checked.
  [ "$(git merge-tree --write-tree origin/main "$head")" = "$(git rev-parse "$head^{tree}")" ] ||
    die "main has changes dev lacks: merge main into dev first"
}
same_as_merged
bash tools/local-ci.sh || die "the checks failed"
record="$(git rev-parse --git-common-dir)/local-ci/$head"
[ "$(head -n 1 "$record" 2>/dev/null)" = pass ] || die "no passing result for $head"
listed() { # check
  [ -f tools/repo.toml ] && tr -d '\r' <tools/repo.toml | awk -v want="$1" -v today="$(date +%F)" '
    function value(line) { sub(/^[^"]*"/, "", line); sub(/".*/, "", line); return line }
    function close_gap() {
      if (check == want && reason != "" && review >= today &&
          review ~ /^[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]$/) found = 1
      check = reason = review = ""
    }
    /^\[/ { close_gap() }
    /^check *= *"/ { check = value($0) }
    /^reason *= *"/ { reason = value($0) }
    /^review *= *"/ { review = value($0) }
    END { close_gap(); exit !found }'
}
# The record's second line reads "pass; not set up: a, b; skipped: c".
unlisted=
while IFS= read -r gap; do
  [ -z "$gap" ] || listed "$gap" || unlisted+=" \"$gap\""
done < <(tail -n 1 "$record" | sed -n 's/.*not set up: \([^;]*\).*/\1/p' | tr ',' '\n' | sed 's/^ *//')
[ -z "$unlisted" ] || die "not set up, and not listed in date in tools/repo.toml:$unlisted"
same_as_merged # the checks take a while
if [ "$(gh pr list --base main --head dev --json number --jq length)" = 0 ]; then
  gh pr create --base main --head dev --title Release --body "The full local checks passed: $(tail -n 1 "$record")."
fi
gh pr merge dev --merge --match-head-commit "$head"
echo "released $head"
