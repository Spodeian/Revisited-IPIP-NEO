#!/usr/bin/env bash
# Coverage of changed lines by the class of each path (ecosystem plan §18.2), from
# tools/repo.toml. The same file in every repo; change it in spodeian-core's shared/ folder.
#
#   bash tools/coverage.sh check               repo.toml has only known keys
#   bash tools/coverage.sh gate <lcov> <base>  lines changed since <base> meet their figure
#   bash tools/coverage.sh judged <base>       "no" if gate would have no figure to meet
#   bash tools/coverage.sh total <lcov>        no more than a point below repo.toml's coverage
#   bash tools/coverage.sh clean <target>      removes a coverage build folder cargo cannot clean
#
# A line that can't sensibly be tested carries "// no-cover: reason". A changed critical file that
# no test builds (wasm only, a feature off, build.rs) fails unless it says "// no-cover-file: reason"
# or has nothing to run (no function, closure or macro call: re-exports, types, constants).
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

# "file line" for each changed line that wants a test.
changed_lines() {
    # Test code is not judged, nor are lines with nothing to run, such as a lone attribute.
    git diff -U0 --no-color --no-ext-diff --src-prefix=a/ --dst-prefix=b/ "$1" -- '*.rs' |
      tr -d '\r' | awk '
      /^\+\+\+ / {
        file = substr($0, 7)
        test = file ~ /(^|\/)(tests|benches|examples)\// || file ~ /(^|\/|_)tests?\.rs$/
        next
      }
      /^@@/ { split($3, at, ","); line = substr(at[1], 2) + 0; next }
      /^\+/ {
        if (!test && $0 !~ /\/\/ no-cover: ./ &&
            $0 !~ /^\+[ \t]*($|\/\/|(pub(\([a-z]+\))? )?(use|mod) )/ &&
            $0 !~ /^\+[ \t]*#!?\[[A-Za-z0-9_:]+([ \t]*\(.*\)|[ \t]*=[ \t]*"[^"]*")?\][ \t\r]*$/) print file " " line
        line++
      }'
}

case ${1:-} in
  # cargo cannot clean a folder that has lost its tag, and cargo-llvm-cov then counts stale results.
  clean)
    cov=$2/llvm-cov-target
    [ ! -d "$cov" ] || [ -f "$cov/CACHEDIR.TAG" ] || rm -rf "$cov"
    ;;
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
  total)
    want=$(tr -d '\r' <"$toml" | sed -nE 's/^coverage *= *([0-9]+).*/\1/p')
    [ -n "$want" ] || exit 0
    awk -F: -v want="$want" '
      /^LF:/ { found += $2 }
      /^LH:/ { hit += $2 }
      END {
        if (!found) { print "the coverage report has no line totals"; exit 1 }
        pct = 100 * hit / found
        printf "total: %.1f%% of lines covered, repo.toml says %d%%\n", pct, want
        exit pct < want - 1
      }' "$2"
    ;;
  judged)
    awk -v classes="$(classes)" '
      BEGIN { n = split(classes, rows, "\n"); for (i = 1; i <= n; i++) { split(rows[i], part, " "); class[part[2]] = part[1] } }
      NF {
        kind = "standard"; best = -1
        for (p in class) if (index($1, p) == 1 && length(p) > best) { best = length(p); kind = class[p] }
        if (kind == "critical" || kind == "standard") found = 1
      }
      END { print found ? "yes" : "no" }' <<<"$(changed_lines "$2")"
    ;;
  gate)
    lcov=$2 base=$3
    changed=$(changed_lines "$base")
    [ -n "$changed" ] || exit 0
    awk -v classes="$(classes)" -v root="$(git rev-parse --show-toplevel)" '
      function kind_of(f,   p, best, kind) {
        kind = "standard"; best = -1
        for (p in class) if (index(f, p) == 1 && length(p) > best) { best = length(p); kind = class[p] }
        return kind
      }
      function excused(f,   l, found, read, runs) {
        while ((getline l < f) > 0) {
          read = 1
          if (l ~ /\/\/ no-cover-file: ./) found = 1
          gsub(/"([^"\\]|\\.)*"/, "\"\"", l) # a "//" inside a string is not a comment
          sub(/\/\/.*/, "", l)
          # A function, a closure or a macro call (which can expand to either) is code to run.
          if (l ~ /(^|[^A-Za-z0-9_])fn[ \t<(]|\||[A-Za-z_][A-Za-z0-9_]*![ \t]*[({[]/) runs = 1
        }
        close(f)
        return found || (read && !runs)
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
  *) echo "usage: bash tools/coverage.sh check | gate <lcov> <base> | judged <base> | total <lcov> | clean <target>" >&2; exit 2 ;;
esac
