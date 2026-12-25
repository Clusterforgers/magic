#!/usr/bin/env bash
# Goal: the closing report of `scripts/check.sh` returns 0 and prints its listings whole under pipefail, however long
# the slow-test warnings and the unit list are, names every unit with its seconds and the 20 slowest tests, and the list
# of what is red names every phase, every failed test and every test that has no verdict.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=probe.bash
source scripts/tests/probe.bash
# shellcheck source=../lib/check-plan.sh
source scripts/lib/check-plan.sh
# shellcheck source=../lib/check-run.sh
source scripts/lib/check-run.sh

# fill <units> <tests per unit>: units whose logs each hold that many unlisted tests over the slow limit.
fill() {
  local u t log
  u_kind=() u_log=() unit_secs=()
  for ((u = 1; u <= $1; u++)); do
    log="$scratch/unit$u.log"
    for ((t = 1; t <= $2; t++)); do echo "test probe_mod_$u::a_long_test_name_number_$t ... ok <9.${t}s>"; done >"$log"
    u_kind[unit$u]=test u_log[unit$u]="$log" unit_secs[unit$u]=$u
  done
}

# strict <command...>: run a command in a subshell under errexit as check.sh does (a `||` would switch errexit off
# inside it); sets out and rc.
strict() {
  set +e
  (
    set -e
    "$@"
  ) >"$scratch/out" 2>&1
  rc=$?
  set -e
  out=$(<"$scratch/out")
}

# report <units> <tests per unit>: run report_units; sets out and rc.
report() {
  fill "$1" "$2"
  strict report_units
}

for size in "1 1" "6 3" "40 200"; do
  read -r units tests <<<"$size"
  report "$units" "$tests"
  check "exit code ($size)" "$rc" 0
  check "units line ($size)" "$(grep -c '^units: ' <<<"$out")" 1
  check "every unit ($size)" "$(grep '^units: ' <<<"$out" | grep -o ' [0-9]*s' | wc -l)" "$units"
  want=$((units * tests < 20 ? units * tests : 20))
  check "warning lines ($size)" "$(sed '/^slowest tests:/,$d' <<<"$out" | grep -c '^  unit')" "$want"
  check "slowest test lines ($size)" "$(sed -n '/^slowest tests:/,/^units:/p' <<<"$out" | grep -c '^  unit')" "$want"
done
report 40 200
check "slowest unit first" "$(sed -n 's/^units: \([^ ]*\) .*/\1/p' <<<"$out")" unit40
echo "test probe::slowest ... ok <99.0s>" >>"$scratch/unit7.log"
strict report_units
check "slowest test first" "$(sed -n '/^slowest tests:/{n;p;}' <<<"$out")" "  unit7: probe::slowest 99.0s"

check "first reads to the end" "$( (seq 1 200000 | first 3 | tr '\n' ' ') && echo ok)" "1 2 3 ok"

# A failing unit whose log names many failed tests: its output stays short, the closing list names every test.
fail_log="$scratch/fail.log"
{
  for ((t = 1; t <= 5000; t++)); do echo "test probe::failing_test_with_a_long_name_$t ... FAILED"; done
  echo "failures:"
  for ((t = 1; t <= 5000; t++)); do echo "    probe::failing_test_with_a_long_name_$t"; done
  echo "test result: FAILED"
} >"$fail_log"
u_kind=([bad]=tests [web]=web [clippy]=phase ["c::x#2"]=tests) unit_crate=()
u_log=([bad]="$fail_log" [web]="$scratch/web.log" [clippy]="$scratch/clippy.log" ["c::x#2"]="$scratch/dead.log")
unit_rerun=([bad]="cargo test -p bad --test it --")
strict unit_failed bad 101 3
check "failed unit: goes on" "$rc" 0
check "failed unit: short output" "$(($(wc -l <<<"$out") <= 82))" 1
# The web names its failed files, clippy is a phase, and a process that died leaves tests without a verdict.
printf ' \033[31mFAIL\033[39m  src/a.test.ts > a > b\n FAIL  src/a.test.ts > a > b\n' >"$scratch/web.log"
printf 'error: a lint\nerror: could not compile\n' >"$scratch/clippy.log"
printf '#!/bin/sh\nif [ "$1" = --list ]; then printf "m::a: test\\nm::b: test\\nm::c: test\\n"; fi\n' >"$scratch/dead"
chmod +x "$scratch/dead"
u_cmd=(["c::x#2"]="$(printf '%s\n' "$scratch/dead" -Z unstable-options --report-time --exact m::a m::b m::c)")
printf 'test m::a ... ok <1.0s>\ntest m::b ... FAILED <1.0s>\nmemory allocation failed\n' >"$scratch/dead.log"
strict report_red
check "nothing red: no list" "$rc|$out" "0|"
strict is_red
check "nothing red" "$rc" 1
red_phases=(fmt "test build") red_units=(clippy bad web "c::x#2")
strict is_red
check "something red" "$rc" 0
strict report_red
check "red: exit code" "$rc" 0
check "red: phases first" "$(head -n 3 <<<"$out" | tr '\n' '|')" "failed: fmt|failed: test build|failed: clippy|"
check "red: every failed test" "$(grep -c '^  bad: probe::' <<<"$out")" 5000
check "red: the web's files" "$(grep '^  web: ' <<<"$out")" "  web: src/a.test.ts > a > b"
check "red: a dead process" "$(grep '^  c::x: ' <<<"$out" | tr '\n' '|')" \
  "  c::x: m::b|  c::x: m::c (no verdict: its process ended first)|"
check "red: a command to run one" "$(grep -c '^  cargo test -p bad --test it -- --exact probe::' <<<"$out")" 5
strict unit_failed clippy 101 3
check "clippy: its errors are shown" "$(grep -c '^error' <<<"$out")" 2

finish check_report
