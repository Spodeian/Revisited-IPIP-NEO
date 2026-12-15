#!/usr/bin/env bash
# Coverage of changed lines by the class of each path (ecosystem plan §18.2), from
# tools/repo.toml. The same file in every repo; change it in spodeian-core's shared/ folder.
#
#   bash tools/coverage.sh check               repo.toml has only known keys
#   bash tools/coverage.sh gate <lcov> <base>  lines changed since <base> meet their figure
#
# A line that can't sensibly be tested carries "// no-cover: reason". A changed critical file that
# no test builds (wasm only, a feature off, build.rs) fails unless it says "// no-cover-file: reason".
# shortcut: in a file that is partly built, lines left out of the build are not judged.
set -euo pipefail
toml=tools/repo.toml
# "critical path/prefix" for every entry of [classes]; arrays may run over several lines.
classes() {
  tr -d '\r' <"$toml" | awk '
    { sub(/[ \t]*#.*/, "") }
    /^\[/ { on = ($0 == "[classes]"); next }
    !on { next }
    /=/ { name = $0; sub(/[ \t]*=.*/, "", name); sub(/^[ \t]+/, "", name) }
    { while (match($0, /"[^"]*"/)) { print name, substr($0, RSTART + 1, RLENGTH - 2); $0 = substr($0, RSTART + RLENGTH) } }'
}

case ${1:-} in
  check)
    tr -d '\r' <"$toml" | awk '
      { sub(/[ \t]*#.*/, "") }
      /^\[/ {
        table = $0
        if (table != "[classes]" && table != "[[gap]]") { print "unknown table " table; bad = 1 }
        next
      }
      !/=/ || /^[ \t]*["\]]/ { next } # an element of an array, or its end
      {
        key = $0; sub(/[ \t]*=.*/, "", key); sub(/^[ \t]+/, "", key)
        known = table == "" ? " kind live_client_site coverage " : \
          table == "[classes]" ? " critical standard surface experiment " : " check reason review "
        if (!index(known, " " key " ")) { print "unknown key " key " " table; bad = 1 }
      }
      END { exit bad }'
    ;;
  gate)
    lcov=$2 base=$3
    # Test code is not judged, nor are lines with nothing to run.
    changed=$(git diff -U0 --no-color --no-ext-diff --src-prefix=a/ --dst-prefix=b/ "$base" -- '*.rs' |
      tr -d '\r' | awk '
      /^\+\+\+ / {
        file = substr($0, 7)
        test = file ~ /(^|\/)(tests|benches|examples)\// || file ~ /(^|\/|_)tests?\.rs$/
        next
      }
      /^@@/ { split($3, at, ","); line = substr(at[1], 2) + 0; next }
      /^\+/ {
        if (!test && $0 !~ /\/\/ no-cover: ./ &&
            $0 !~ /^\+[ \t]*($|\/\/|(pub(\([a-z]+\))? )?(use|mod) )/) print file " " line
        line++
      }')
    [ -n "$changed" ] || exit 0
    awk -v classes="$(classes)" -v root="$(git rev-parse --show-toplevel)" '
      function kind_of(f,   p, best, kind) {
        kind = "standard"; best = -1
        for (p in class) if (index(f, p) == 1 && length(p) > best) { best = length(p); kind = class[p] }
        return kind
      }
      function excused(f,   l, found) {
        while ((getline l < f) > 0) if (l ~ /\/\/ no-cover-file: ./) found = 1
        close(f)
        return found
      }
      BEGIN {
        n = split(classes, rows, "\n")
        for (i = 1; i <= n; i++) { split(rows[i], part, " "); class[part[2]] = part[1] }
        need["critical"] = 90; need["standard"] = 80
      }
      NR == FNR { # the changed lines
        want[$1, $2] = 1; files[$1] = 1; next
      }
      /^SF:/ {
        path = substr($0, 4); sub(/\r$/, "", path); gsub(/\\/, "/", path); file = ""
        reports++
        for (f in files) if (tolower(path) == tolower(root "/" f) || path == f) file = f
        if (file != "") measured[file] = 1
        next
      }
      /^DA:/ && file != "" {
        split(substr($0, 4), da, ",")
        if (!((file, da[1]) in want)) next
        kind = kind_of(file)
        total[kind]++
        if (da[2] + 0 > 0) hit[kind]++
        else missed[kind] = missed[kind] "  " file ":" da[1] "\n"
      }
      END {
        for (kind in total) {
          if (!(kind in need)) continue
          pct = int(100 * hit[kind] / total[kind])
          printf "%s: %d%% of %d changed lines covered, %d%% needed\n", kind, pct, total[kind], need[kind]
          if (pct < need[kind]) { printf "%s", missed[kind]; bad = 1 }
        }
        if (!reports) { print "the coverage report is empty"; bad = 1 }
        for (f in files) {
          if (f in measured) continue
          print "not measured (no test builds it): " f
          if (kind_of(f) == "critical" && !excused(f)) { print "  critical code must be measured, or say why not"; bad = 1 }
        }
        exit bad
      }' <(printf '%s\n' "$changed") "$lcov"
    ;;
  *) echo "usage: bash tools/coverage.sh check | gate <lcov> <base>" >&2; exit 2 ;;
esac
