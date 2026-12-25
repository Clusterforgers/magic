#!/usr/bin/env bash
# shellcheck disable=SC2034,SC2154 # the libraries share globals with check.sh
# Test binaries as units of scripts/check.sh: reads the artifacts of `cargo test --no-run --message-format=json`.
# Sourced by check.sh after check-plan.sh and check-run.sh.

# unit_crate <unit>: the crate a unit tests; crate_left <crate>: its units still running.
declare -A unit_crate=() crate_left=()
REPLY_WORDS=()
# alone_units: binaries that run by themselves on the whole share once the others are done, with run_alone set (every
# mode but gate); none by default, since the heavy binaries run as shards (MTG_ALONE_UNITS names some).
alone_units="${MTG_ALONE_UNITS-}"
run_alone=0

# is_alone <unit>: the unit runs by itself.
is_alone() { ((run_alone)) && [[ " $alone_units " == *" $1 "* ]]; }

# slice_words <exe> <unit> <skip args...>: sets REPLY_WORDS to the exact names of the tests the unit runs in this seed
# slice (the slow list applied as well) and prints how many it runs; fails when it runs none.
slice_words() {
  local exe="$1" unit="$2" skips="" all kept
  shift 2
  while (($#)); do
    if [[ "$1" == --skip ]] && (($# > 1)); then
      skips+="$2"$'\n'
      shift
    fi
    shift
  done
  all=$("$exe" --list --format terse 2>/dev/null | sed -n 's/: test$//p')
  mapfile -t REPLY_WORDS < <(printf '%s\n' "$all" | sed '/^$/d' | slice_tests "$unit" "$seed_slice" "$skips")
  kept=${#REPLY_WORDS[@]}
  echo "$unit: seed slice $seed_slice runs $kept of $(printf '%s\n' "$all" | sed '/^$/d' | wc -l) tests"
  ((kept > 0))
}

# One line, because the words of a unit are kept one per line.
# shellcheck disable=SC2016 # the script runs in a child shell
web_script='rc=0; pnpm --silent typecheck || rc=1; pnpm --silent lint || rc=1; pnpm --silent format || rc=1; if [ "$1" = full ]; then pnpm --silent test || rc=1; else pnpm exec vitest run --changed "$2" --passWithNoTests || rc=1; fi; exit $rc'

# add_web_unit <web dir> <full|changed> <base>: the web checks, with every test or only those a diff against base touches.
add_web_unit() {
  add_unit web web "$1" "$web_threads" "" "$(printf '%s\n' bash -c "$web_script" _ "$2" "$3")"
}

# unit_secs_file: the seconds of the last passing run of each unit, one "<unit> <seconds>" line per run. A run of every
# test keeps `unit-secs.full`, a gate or seed-slice run `unit-secs.gate` (check.sh switches it): a binary whose slow
# tests the gate skips is not sized by its gate seconds in a run of every test.
unit_secs_file="${stamp_file%/*}/unit-secs.full"

# record_unit_secs: remember how long each test binary of the run took, once the scheduler is done (the newest 500
# runs are kept). A unit that failed, and a binary with a failed shard, may have ended early: it is left out.
record_unit_secs() {
  local name
  mkdir -p "${unit_secs_file%/*}"
  for name in "${!unit_secs[@]}"; do
    is_test_unit "$name" || continue
    [[ -v unit_red[$name] || "$name" == *"#"* ]] || echo "$name ${unit_secs[$name]}"
  done >>"$unit_secs_file"
  if (($(wc -l <"$unit_secs_file") > 1000)); then
    tail -n 500 "$unit_secs_file" >"$unit_secs_file.tmp" && mv "$unit_secs_file.tmp" "$unit_secs_file"
  fi
}

# test_secs_file: the seconds of every test over half a second, "<unit>\t<test>\t<seconds>" by its last passing run
# (shared by every mode and worktree); it sizes the shards of a binary.
test_secs_file="${stamp_file%/*}/test-secs"

# record_test_history: keep the seconds of every test that passed, also those of a unit that failed.
record_test_history() {
  local name args=()
  for name in "${!unit_secs[@]}"; do
    ! is_test_unit "$name" || [[ ! -s "${u_log[$name]:-}" ]] || args+=("${name%%#*}=${u_log[$name]}")
  done
  ((${#args[@]} == 0)) || record_test_secs "$test_secs_file" "${args[@]}"
}

# shard_words <exe> <unit> <skip args...>: when the unit's recorded tests weigh shard_min seconds or more, sets SHARDS to
# one line per shard "<seconds>\t<name>\t<name>..." (heaviest first) of the tests the run takes (seed slice and slow
# list applied) and succeeds; otherwise fails and the binary runs as one unit.
SHARDS=()
shard_words() {
  local exe="$1" unit="$2" skips="" slice=1/1
  shift 2
  SHARDS=()
  (($(history_total "$unit" "$test_secs_file") >= shard_min)) || return 1
  while (($#)); do
    if [[ "$1" == --skip ]] && (($# > 1)); then
      skips+="$2"$'\n'
      shift
    fi
    shift
  done
  if [[ "${seed_slice:-all}" != all ]] && sliced_unit "$unit"; then slice="$seed_slice"; fi
  mapfile -t SHARDS < <("$exe" --list --format terse 2>/dev/null | sed -n 's/: test$//p' |
    slice_tests "$unit" "$slice" "$skips" | shard_plan "$unit" "$test_secs_file" "$shard_target" |
    awk -F'\t' '{ if (!($1 in load)) { load[$1] = $2; n++ } names[$1] = names[$1] "\t" $3 }
      END { for (k = 1; k <= n; k++) print load[k] names[k] }')
  ((${#SHARDS[@]} > 0)) || return 1
  if [[ "$slice" != 1/1 ]]; then
    echo "$unit: seed slice $slice runs $(printf '%s\n' "${SHARDS[@]}" | awk -F'\t' '{ n += NF - 1 } END { print n }')" \
      "tests in ${#SHARDS[@]} shards"
  fi
}

# order_queue: the queued units by their expected seconds, the longest first (a stable sort: units without a record keep
# their order after them).
order_queue() {
  local name i=0
  ((${#queue[@]} > 1)) || return 0
  mapfile -t queue < <(for name in "${queue[@]}"; do
    i=$((i + 1))
    printf '%s\t%s\t%s\n' "${u_expect[$name]:-0}" "$i" "$name"
  done | sort -t$'\t' -k1,1nr -k2,2n | cut -f3)
}

# seed_units: the binaries whose long tests play their seeds on several threads (`for_each_seed`, MTG_SEED_WORKERS):
# a shard of one such test gets threads for its seeds.
seed_units="mtg-testkit::"

# add_shards <unit> <kind> <dir> <env lines> <exe>: one unit per line of SHARDS, named <unit>#<k>.
add_shards() {
  local unit="$1" kind="$2" dir="$3" env_lines="$4" exe="$5" line k=0 load
  local -a names
  for line in "${SHARDS[@]}"; do
    k=$((k + 1))
    IFS=$'\t' read -r -a names <<<"$line"
    load="${names[0]%.*}"
    names=("${names[@]:1}")
    add_unit "$unit#$k" "$kind" "$dir" auto "$env_lines" \
      "$(printf '%s\n' "$exe" -Z unstable-options --report-time --exact "${names[@]}")"
    u_expect[$unit#$k]="$load"
    if ((${#names[@]} == 1)) && [[ "$unit" == "$seed_units"* ]]; then u_seeds[$unit#$k]=1; fi
    unit_crate[$unit#$k]="${unit_crate[$unit]}"
    unit_rerun[$unit#$k]="${unit_rerun[$unit]}"
    [[ -z "${unit_sliced[$unit]:-}" ]] || unit_sliced[$unit#$k]=1
  done
  shard_left[$unit]=$k shard_total[$unit]=$k
}

# unit_name <crate> <target> <target kind>: the name of a test binary as a unit (sets REPLY).
unit_name() {
  case "$3" in
    lib) REPLY="$1::lib" ;;
    bin) REPLY="$1::bin:$2" ;;
    *) REPLY="$1::$2" ;;
  esac
}

# add_test_units <json log> <skip args...>: one unit per test binary of the log, the longest first by the seconds of
# its last run, then the biggest; the first takes the most threads. A binary runs from its crate folder with the
# environment cargo gives a test, so the feature set of the one build is the one tested.
add_test_units() {
  local json="$1" root kind dir target tkind exe id crate ver name env_lines row weight
  local -A crate_of_dir=() bin_env=() last_secs=()
  local -a rows=() sorted=() words all_skips
  shift
  all_skips=("$@")
  root=$(pwd)
  for crate in "${all_crates[@]}"; do crate_of_dir["$root/${crate_dir[$crate]}"]="$crate"; done
  if [[ -s "$unit_secs_file" ]]; then
    while read -r name row; do last_secs[$name]="$row"; done <"$unit_secs_file"
  fi
  mapfile -t rows < <(jq -r 'select(.reason == "compiler-artifact" and .executable != null)
    | [(if .profile.test then "test" else "bin" end), (.manifest_path | rtrimstr("/Cargo.toml")), .target.name,
       .target.kind[0], .executable, .package_id] | @tsv' "$json")
  for row in "${rows[@]}"; do
    IFS=$'\t' read -r kind dir target tkind exe id <<<"$row"
    if [[ "$kind" == bin && "$tkind" == bin ]]; then
      bin_env[$dir]+="CARGO_BIN_EXE_$target=$exe"$'\n'
    elif [[ "$kind" == test ]]; then
      unit_name "${crate_of_dir[$dir]:-}" "$target" "$tkind"
      sorted+=("${last_secs[$REPLY]:-0}"$'\t'"$(stat -c %s "$exe")"$'\t'"$row")
    fi
  done
  ((${#sorted[@]} == 0)) || mapfile -t sorted < <(printf '%s\n' "${sorted[@]}" | sort -t$'\t' -k1,1rn -k2,2rn)
  for row in "${sorted[@]}"; do
    IFS=$'\t' read -r _ _ kind dir target tkind exe id <<<"$row"
    crate="${crate_of_dir[$dir]:-}"
    [[ -n "$crate" ]] || continue
    ver="${id##*#}"
    ver="${ver##*@}"
    unit_name "$crate" "$target" "$tkind"
    name="$REPLY"
    # A release runs the card crates with their slow tests.
    if runs_whole "$crate"; then set --; else set -- "${all_skips[@]}"; fi
    # Shards weigh test-seconds: so does a whole binary with recorded tests, else the seconds of its last run.
    weight=$(history_total "$name" "$test_secs_file")
    if ((weight > 0)); then
      u_expect[$name]="$weight"
    elif [[ -n "${last_secs[$name]:-}" ]]; then
      u_expect[$name]="${last_secs[$name]}"
    fi
    env_lines="CARGO_MANIFEST_DIR=$dir"$'\n'"CARGO_PKG_NAME=$crate"$'\n'"CARGO_PKG_VERSION=$ver"$'\n'"RUSTC_BOOTSTRAP=1"
    env_lines+=$'\n'"${bin_env[$dir]:-}"
    words=("$exe" -Z unstable-options --report-time "$@")
    case "$tkind" in
      lib) unit_rerun[$name]="cargo test -p $crate --lib --" ;;
      bin) unit_rerun[$name]="cargo test -p $crate --bin $target --" ;;
      *) unit_rerun[$name]="cargo test -p $crate --test $target --" ;;
    esac
    kind=tests
    [[ "$pg_crates" != *" $crate "* ]] || kind=pg
    unit_crate[$name]="$crate"
    if [[ "${seed_slice:-all}" != all ]] && sliced_unit "$name"; then unit_sliced[$name]=1; fi
    if ! is_alone "$name" && shard_words "$exe" "$name" "$@"; then
      add_shards "$name" "$kind" "$dir" "$env_lines" "$exe"
      crate_left[$crate]=$((${crate_left[$crate]:-0} + ${shard_left[$name]}))
      continue
    fi
    if [[ -n "${unit_sliced[$name]:-}" ]]; then
      slice_words "$exe" "$name" "$@" || continue
      words=("$exe" -Z unstable-options --report-time --exact "${REPLY_WORDS[@]}")
    fi
    add_unit "$name" "$kind" "$dir" auto "$env_lines" "$(printf '%s\n' "${words[@]}")"
    ! is_alone "$name" || u_alone[$name]=1
    crate_left[$crate]=$((${crate_left[$crate]:-0} + 1))
  done
  order_queue
  set -- "${all_skips[@]}"
  # Doc tests need cargo itself; no crate has any today.
  for crate in "${!crate_left[@]}"; do
    grep -rqE '^\s*//[/!]\s*```' "${crate_dir[$crate]}/src" 2>/dev/null || continue
    kind=tests
    [[ "$pg_crates" != *" $crate "* ]] || kind=pg
    add_unit "$crate::doc" "$kind" "$root" auto "" "$(printf '%s\n' cargo test --doc -p "$crate" --quiet -- "$@")"
    unit_crate["$crate::doc"]="$crate"
    crate_left[$crate]=$((crate_left[$crate] + 1))
  done
}
