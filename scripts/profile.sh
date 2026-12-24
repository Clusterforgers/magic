#!/usr/bin/env bash
# Measures the profile of docs/performance.md (Profile) again: the engine's instructions per answer, the tables of a
# callgrind run, and the slowest test binaries and tests the checks recorded.
#
#   scripts/profile.sh engine [games] [seats] [first seed]  instructions per answer of seeded Commander bot games
#   scripts/profile.sh top <callgrind.out> [n]                our functions by inclusive share of the instructions
#   scripts/profile.sh calls <callgrind.out> <regex>         calls of the functions whose name matches
#   scripts/profile.sh tests [n]                              slowest binaries (gate and full runs) and tests on record
#
# perf and callgrind_annotate come from PATH, else from `nix shell nixpkgs#perf nixpkgs#valgrind`.
set -euo pipefail
cd "$(dirname "$0")/.."

records="$(dirname "${MTG_CHECK_STAMPS:-${XDG_CACHE_HOME:-$HOME/.cache}/mtg-check/stamps}")"

# tool <name> <nix package> <args...>: runs a profiling tool from PATH or from nixpkgs.
tool() {
  local name="$1" package="$2"
  shift 2
  if command -v "$name" >/dev/null; then "$name" "$@"; else nix shell "nixpkgs#$package" -c "$name" "$@"; fi
}

# instructions <command...>: the user-space instructions the command runs; its own output goes to stderr.
instructions() {
  local stat
  stat=$(mktemp)
  tool perf perf stat -x, -e instructions:u -o "$stat" "$@" >&2
  awk -F, '/instructions/ { print $1 }' "$stat"
  rm -f "$stat"
}

engine() {
  local games="${1:-4}" seats="${2:-4}" first="${3:-0}" setup played answers out
  cargo build -q --profile profiling -p mtg-testkit --example action_cost
  local bin=target/profiling/examples/action_cost
  setup=$(instructions "$bin" "$games" "$seats" "$first" --setup 2>/dev/null)
  out=$(mktemp)
  played=$(instructions "$bin" "$games" "$seats" "$first" 2>"$out")
  answers=$(grep -o '[0-9]* answers' "$out" | cut -d' ' -f1)
  cat "$out"
  rm -f "$out"
  echo "instructions: setup $setup, games $((played - setup)), per answer $(((played - setup) / answers))"
}

# first <n>: the first n lines of stdin, read to the end so no writer before it dies of a closed pipe.
first() {
  awk -v n="$1" 'NR <= n'
}

# top <callgrind.out> [n]: the functions of our crates by inclusive share, each once.
top() {
  tool callgrind_annotate valgrind --auto=no --inclusive=yes --threshold=100 "$1" 2>/dev/null |
    sed -n '/file:function/,$p' | grep -E 'mtg_[a-z]+::' |
    sed -E 's#^ *[0-9,]+ \( *([0-9.]+)%\)  [^:]*:#\1% #; s# \[[^]]*\]$##' |
    awk '!seen[$2]++' | first "${2:-40}"
}

# calls <callgrind.out> <regex>: how often the functions whose name matches were called, most first.
calls() {
  awk -v want="$2" '
    /^c?fn=\(/ {
      id = substr($0, index($0, "(") + 1); id = substr(id, 1, index(id, ")") - 1)
      word = substr($0, index($0, ")") + 2)
      if (word != "") name[id] = word
      if (/^cfn/) callee = id
      next
    }
    /^calls=/ { split($0, a, /[= ]/); count[callee] += a[2] }
    END { for (c in count) if (name[c] ~ want) printf "%d %s\n", count[c], name[c] }
  ' "$1" | sort -rn
}

# last <file>: the last seconds recorded for each key of a `<key> <secs>` file, most first.
last() {
  [[ -f "$1" ]] || return 0
  awk '{ secs[$1] = $2 } END { for (k in secs) print secs[k], k }' "$1" | sort -rn
}

tests() {
  local n="${1:-20}" line secs unit name mark
  echo "gate binaries (unit-secs.gate):"
  last "$records/unit-secs.gate" | first "$n"
  echo "full binaries (unit-secs.full):"
  last "$records/unit-secs.full" | first "$n"
  echo "slowest tests (test-secs; * on the slow list, skipped by the gate):"
  [[ -f "$records/test-secs" ]] || return 0
  awk -F'\t' '{ secs[$1 "\t" $2] = $3 } END { for (k in secs) print secs[k] "\t" k }' "$records/test-secs" |
    sort -rn | first "$n" | while IFS=$'\t' read -r secs unit name; do
      mark=" "
      while IFS= read -r line; do
        [[ -n "$line" && "$line" != \#* && "$name" == *"$line"* ]] && mark="*" && break
      done <scripts/slow-tests.txt
      echo "$secs $mark $unit $name"
    done
}

case "${1:-}" in
  engine | top | calls | tests)
    command="$1"
    shift
    "$command" "$@"
    ;;
  *)
    sed -n '4,8p' "$0" | sed 's/^# //'
    exit 2
    ;;
esac
