#!/usr/bin/env bash
# Usage: scripts/check.sh [fast|rust|web|all|affected [BASE]|gate [BASE]|release [BASE]] [--force] [--stop] [--list]
#   (default: all)
#   fast: fmt + prettier of the staged web files + clippy + script tests   rust: fast + cargo tests   web: web checks only   all: everything
#   affected: fast, then only the tests a diff against BASE (default: the merge-base with origin/main) can break
#     (the orchestrator, once per batch; slow tests included).
#   gate: for agents, every commit: fmt, clippy and tests of the crates the diff changes, `cargo check` of the crates
#     that depend on them, the web checks when web/ changed; the tests of scripts/slow-tests.txt are skipped.
#   release: the gate and the slow card tests in one schedule: the gate's crates, with the crates of card_crates tested
#     whole whenever the diff can change what a card does. One command and one list of what is red before a tag.
# Everything runs to its end and the run closes with every phase and test that is red; `--stop` ends it at the first
# failure (`fast`, the commit hook, does so by itself).
#   `--list` prints the chosen phases and exits (`affected --list BASE HEAD` lists the diff of two commits).
# A phase that passed on the same content (sources of a crate and of its workspace dependencies, Cargo.lock, toolchain)
# leaves a stamp in ~/.cache/mtg-check; every worktree with that content skips it unless --force.
# Test binaries and the web checks run side by side within a thread budget: the cores (MTG_TEST_THREADS) split among
# the checks running, the longest first with the most threads (RUST_TEST_THREADS fixes them); a binary whose recorded
# tests weigh enough runs as shards (MTG_SHARD_MIN, MTG_SHARD_TARGET seconds); a process is killed after
# MTG_TEST_TIMEOUT minutes (default 40; a float is fine). CARGO_BUILD_JOBS (default: the thread share) bounds the compiles.
# A unit starts only while the memory the running ones took in earlier runs leaves room for it (MTG_TEST_MEMORY, MiB).
# Each Postgres test binary gets a throwaway server (docker); without docker or with MTG_PG_SHARED=1 they share
# DATABASE_URL one at a time under a machine-wide lock.
set -euo pipefail
cd "$(dirname "$0")/.."

build_jobs="${CARGO_BUILD_JOBS:-}"
# shellcheck source=lib/check-plan.sh
source scripts/lib/check-plan.sh
# shellcheck source=lib/check-run.sh
source scripts/lib/check-run.sh
# shellcheck source=lib/check-units.sh
source scripts/lib/check-units.sh
# shellcheck source=lib/check-web.sh
source scripts/lib/check-web.sh

mode=all force=0 list=0 stop="" revs=()
for arg in "$@"; do
  case "$arg" in
    fast | rust | web | all | affected | gate | release) mode="$arg" ;;
    --force) force=1 ;;
    --stop) stop=1 ;;
    --list) list=1 ;;
    -*) echo "unknown option: $arg" >&2 && exit 2 ;;
    *) revs+=("$arg") ;;
  esac
done
if [[ " affected gate release " != *" $mode "* ]] && ((${#revs[@]} || list)); then
  echo "BASE and --list belong to the affected, gate and release modes" >&2
  exit 2
fi
if [[ "$mode" == gate || "$mode" == release ]]; then gate=1; else run_alone=1; fi
if [[ -n "$stop" || "$mode" == fast ]]; then stop_early=1; fi

phases=("fmt" "web format" "clippy" "check" "script tests" "test build" "tests" "lock wait" "web")
declare -A secs=()
trap 'kill_units; pg_stop_all; keep_logs; drop_run_dir; rm -f "$lease_dir/run.$$"' EXIT
trap 'exit 130' INT TERM

# --- Diff --------------------------------------------------------------------------------------------------------

base="" head_rev="" nfiles=0
changed_files() {
  if [[ -n "$head_rev" ]]; then
    git diff --name-only "$base" "$head_rev"
  else
    git diff --name-only "$base"
    git ls-files --others --exclude-standard
  fi
}

# --- Stamps ------------------------------------------------------------------------------------------------------

snap="" test_kind=test web_key="" web_name="-"

# passed <kind> <name>: the phase passed before on this content.
passed() {
  [[ -n "$snap" ]] && ((!force)) && [[ -s "$stamp_file" ]] || return 1
  stamp_line "$snap" "$1" "$2"
  grep -qxF "$REPLY" "$stamp_file"
}

# stamp <kind> <name>: record that the phase passed on this content.
stamp() {
  [[ -n "$snap" ]] || return 0
  stamp_line "$snap" "$1" "$2"
  mkdir -p "$(dirname "$stamp_file")"
  echo "$REPLY" >>"$stamp_file"
  if (($(wc -l <"$stamp_file") > 5000)); then
    tail -n 2000 "$stamp_file" >"$stamp_file.tmp" && mv "$stamp_file.tmp" "$stamp_file"
  fi
}

# --- Plan --------------------------------------------------------------------------------------------------------

other_sel=() pg_sel=() clippy_sel=() check_sel=()
declare -A tested=()

[[ "$mode" == web ]] || load_graph
case "$mode" in
  rust | all) for name in "${all_crates[@]}"; do hit[$name]=1; done ;;
  affected | gate | release)
    base="${revs[0]:-$(git merge-base HEAD origin/main 2>/dev/null || git merge-base HEAD main)}"
    base=$(git rev-parse --verify "$base^{commit}")
    head_rev="${revs[1]:-}"
    while IFS= read -r f; do
      [[ -n "$f" ]] || continue
      classify "$f"
      nfiles=$((nfiles + 1))
    done < <(changed_files)
    if ((select_all)); then
      for name in "${all_crates[@]}"; do hit[$name]=1; done
    fi
    # The web sees only the bindings: a change elsewhere that alters them also changes the generated files.
    [[ -v hit[mtg-protocol] ]] && web_sel=full
    if ((gate)); then
      for name in "${!hit[@]}"; do tested[$name]=1; done
      if [[ "$mode" == release ]]; then
        while IFS= read -r name; do tested[$name]=1; done < <(card_crates_hit)
      fi
      close_over_dependents
      for name in "${all_crates[@]}"; do
        [[ -v hit[$name] && ! -v tested[$name] ]] && check_sel+=("$name")
        if [[ -v tested[$name] ]]; then hit[$name]=1; else unset "hit[$name]"; fi
      done
    else
      close_over_dependents
    fi
    for name in "${!input_hit[@]}"; do hit[$name]=1; done
    ;;
esac
[[ "$mode" == all || "$mode" == web ]] && web_sel=full
[[ -d web ]] || web_sel=none
seed_slice "$mode" "${head_rev:-HEAD}" || exit 2
seed_slice="$REPLY"
# A gate pass, and a run of one seed slice, leaves a `gate-test` stamp that `affected` does not accept and keeps the
# seconds of its binaries apart from the runs of every test.
if ((gate)) || [[ "$seed_slice" != all ]]; then
  test_kind="gate-test"
  unit_secs_file="${unit_secs_file%.full}.gate"
fi

# The content of the working tree names what was checked; a diff of two commits checks nothing.
if [[ -z "$head_rev" ]] && { ((!list)) || [[ -s "$stamp_file" ]]; }; then
  snap=$(snapshot_tree) || snap=""
fi

if [[ "$mode" != web ]]; then
  for name in "${all_crates[@]}"; do
    if ((gate)); then [[ -v hit[$name] ]] || continue; fi
    passed clippy "$name" || clippy_sel+=("$name")
  done
  checked=()
  for name in "${check_sel[@]}"; do
    passed check "$name" || checked+=("$name")
  done
  check_sel=("${checked[@]}")
  for name in "${all_crates[@]}"; do
    [[ -v hit[$name] ]] || continue
    # A release takes no gate pass for a crate whose slow tests it runs.
    kind=$(test_kind_of "$name")
    if passed "$kind" "$name" || { ((gate)) && passed test "$name"; }; then
      echo "tests of $name: skipped: content already passed"
      continue
    fi
    if [[ "$pg_crates" == *" $name "* ]]; then pg_sel+=("$name"); else other_sel+=("$name"); fi
  done
fi
if [[ "$web_sel" != none ]]; then
  if [[ "$web_sel" == full ]]; then
    web_key=web web_name=-
  else
    tree_at "$base" web
    web_key=web-changed web_name="$REPLY"
  fi
  if passed "$web_key" "$web_name" || { [[ "$web_key" == web-changed ]] && passed web -; }; then
    echo "web: skipped: content already passed"
    web_sel=none
  fi
fi

print_plan() {
  [[ -z "$base" ]] || echo "base: $base"
  [[ -z "$base" ]] || echo "changed files: $nfiles"
  echo "fmt"
  echo "clippy: ${clippy_sel[*]:--}"
  ((!gate)) || echo "check: ${check_sel[*]:--}"
  echo "script tests"
  echo "tests without Postgres: ${other_sel[*]:--}"
  echo "tests with Postgres: ${pg_sel[*]:--}"
  echo "web: $web_sel"
  ((!gate)) || echo "slow tests skipped: $(slow_entries | wc -l) entries of $slow_file"
  [[ "$mode" != release ]] || echo "slow tests run: ${card_crates# }"
  echo "seed slice: $seed_slice (suites of $slice_file)"
  echo "binary seconds: ${unit_secs_file##*/}"
}

if ((list)); then
  print_plan
  exit 0
fi
[[ " affected gate release " != *" $mode "* ]] || print_plan

# --- Run ---------------------------------------------------------------------------------------------------------

# phase <name> <command...>: run the command and record its seconds; a failure is kept for the end (or ends the run).
phase() {
  local name="$1" start=$SECONDS rc=0
  shift
  "$@" || rc=$?
  secs[$name]=$((SECONDS - start))
  ((rc)) || return 0
  echo "$name: FAILED"
  red_phases+=("$name")
  if ((stop_early)); then
    kill_units
    report_red
    exit 1
  fi
}

# pkg_args <crate...>: `-p` arguments for cargo.
pkg_args() {
  local name
  for name in "$@"; do printf -- '-p\n%s\n' "$name"; done
}

# scope_args <crate...>: `--workspace` when every crate is named, else one `-p` per crate (sets scope).
scope_args() {
  if (($# == ${#all_crates[@]})); then scope=(--workspace); else mapfile -t scope < <(pkg_args "$@"); fi
}

# lint_unit <clippy|check> <crates...>: clippy (with `-D warnings`) or check over the crates as a unit, so the tests
# build and run beside it. It has a target directory of its own (lint_target): two cargo calls on one wait for each other.
lint_unit() {
  local cmd="$1" jobs scope=() tail=()
  shift
  (($#)) || return 0
  [[ "$cmd" != clippy ]] || tail=(-- -D warnings)
  scope_args "$@"
  jobs=$(lint_jobs "$(current_share)" "$mode")
  add_unit "$cmd" phase "$root" "$jobs" "CARGO_BUILD_JOBS=${build_jobs:-$jobs}"$'\n'"CARGO_TARGET_DIR=$lint_target" \
    "$(printf '%s\n' nice cargo "$cmd" "${scope[@]}" --all-targets --quiet --keep-going "${tail[@]}")"
}

# script_unit: the script tests side by side as a unit; it fails when one of them fails.
script_unit() {
  # shellcheck disable=SC2016 # the script runs in a child shell
  add_unit "script tests" phase "$root" 2 "" "$(printf '%s\n' bash -c \
    'rc=0 pids=(); for t in scripts/tests/*.sh; do "$t" & pids+=("$!"); done; for p in "${pids[@]}"; do wait "$p" || rc=1; done; exit "$rc"')"
}

# on_unit_ok <unit>: a crate whose binaries all passed leaves its stamp; so do the web and the linted crates.
on_unit_ok() {
  local name="$1" crate="${unit_crate[$1]:-}"
  if [[ "$name" == web ]]; then
    stamp "$web_key" "$web_name"
  elif [[ "$name" == clippy ]]; then
    for crate in "${clippy_sel[@]}"; do stamp clippy "$crate"; done
  elif [[ "$name" == check ]]; then
    for crate in "${check_sel[@]}"; do stamp check "$crate"; done
  elif [[ -n "$crate" ]]; then
    crate_left[$crate]=$((crate_left[$crate] - 1))
    if ((crate_left[$crate] == 0)) && [[ ! -v red_build ]]; then stamp "$(test_kind_of "$crate")" "$crate"; fi
  fi
}

# on_unit_end <unit>: the check of the dependents follows clippy, whose target directory it shares.
on_unit_end() {
  [[ "${u_kind[$1]}" != phase ]] || secs[$1]="${unit_secs[$1]}"
  [[ "$1" != clippy ]] || lint_unit check "${check_sel[@]}"
}

# build_tests <packages...>: the test binaries of the packages; one that does not build leaves the others to run.
build_tests() {
  nice cargo build "$@" --tests --examples --quiet --keep-going --message-format=json-render-diagnostics >"$json" || {
    red_build=1
    return 1
  }
}

root=$(pwd)
take_lease
# The compiles take the thread share of this check unless CARGO_BUILD_JOBS fixes them.
export CARGO_BUILD_JOBS="${build_jobs:-$(current_share)}"
init_units
# The web checks do not touch cargo: start them first, they run while the Rust phases compile.
if [[ "$web_sel" != none ]]; then
  add_web_unit "$root/web" "$web_sel" "$base"
  start_ready
fi

if [[ "$mode" != web ]]; then
  phase "fmt" cargo fmt --all --check
  # The web unit, when it runs, checks every web file; otherwise the staged ones are checked here.
  [[ "$web_sel" != none ]] || phase "web format" staged_web_format
  # The script tests run a minute of small programs: they begin first and the compiles let them go ahead (nice), since a
  # program waits its turn at each start.
  script_unit
  start_ready
  # Clippy runs beside the test build and the tests.
  if ((${#clippy_sel[@]})); then
    lint_unit clippy "${clippy_sel[@]}"
  else
    echo "clippy: nothing to do"
    lint_unit check "${check_sel[@]}"
  fi
  start_ready
fi

skip_args=()
((!gate)) || mapfile -t skip_args < <(slow_skip_args)
if ((${#other_sel[@]} + ${#pg_sel[@]})); then
  json="$run_dir/build.json"
  mapfile -t pkgs < <(pkg_args "${other_sel[@]}" "${pg_sel[@]}")
  phase "test build" build_tests "${pkgs[@]}"
  reap_done
  if ((${#pg_sel[@]})); then
    pg_pick_mode
    # Shared mode: reuse a Postgres that is already listening (e.g. another worktree started one).
    if [[ "$pg_mode" == shared ]] && command -v docker >/dev/null && [[ -f docker-compose.yml ]] && ! (exec 3<>/dev/tcp/127.0.0.1/5432) 2>/dev/null; then
      docker compose up -d --wait db >/dev/null
    fi
    export DATABASE_URL="${DATABASE_URL:-postgres://magic:magic@localhost:5432/magic}"
  fi
  add_test_units "$json" "${skip_args[@]}"
fi
tests_start=$SECONDS
run_units
secs["tests"]=$((SECONDS - tests_start))
record_unit_secs
record_unit_mem
record_test_history
report_units

for name in "${phases[@]}"; do
  [[ -v secs[$name] ]] && echo "$name: ${secs[$name]}s"
done
if is_red; then
  report_red
  echo "check ($mode): FAILED"
  exit 1
fi
echo "check ($mode): ok"
