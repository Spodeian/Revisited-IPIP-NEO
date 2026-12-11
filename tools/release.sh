#!/usr/bin/env bash
# Merges dev into main, and only if what lands on main is exactly what passed the full checks.
# The same file in every repo with a dev branch (ecosystem plan §11.4). The user runs it.
#
#   bash tools/release.sh [--accept-gaps]
#
# A merge made on GitHub never runs the pre-push hook, and a private repo cannot require a
# status, so this is what keeps main passing there. It never deletes dev.
set -eu
cd "$(git rev-parse --show-toplevel)"
die() { echo "release refused: $*" >&2; exit 1; }
case ${1:-} in
  '' | --accept-gaps) ;;
  *) echo "usage: bash tools/release.sh [--accept-gaps]" >&2; exit 2 ;;
esac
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
if grep -q 'not set up:' "$record" && [ "${1:-}" != --accept-gaps ]; then
  die "$(tail -n 1 "$record"). Set those up, or add --accept-gaps"
fi
same_as_merged # the checks take a while
if [ "$(gh pr list --base main --head dev --json number --jq length)" = 0 ]; then
  gh pr create --base main --head dev --title Release --body "The full local checks passed: $(tail -n 1 "$record")."
fi
gh pr merge dev --merge --match-head-commit "$head"
echo "released $head"
