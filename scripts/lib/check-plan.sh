#!/usr/bin/env bash
# shellcheck disable=SC2034,SC2154 # the libraries share globals with check.sh
# Plan helpers of scripts/check.sh: crate graph, selection by diff, content keys, stamps, slow-test list, thread budget.
# Sourced by check.sh and the script tests; defines functions and tables only.

# Only these crates connect to Postgres (`sqlx::test`); the others run without the database or the lock.
pg_crates=" mtg-db mtg-server mtg-cli "
# The crates whose slow tests decide what every card does: `release` runs them whole.
card_crates=" mtg-cards mtg-cli "
# Clippy and `cargo check` build here, so they run beside the test build instead of waiting for its lock.
lint_target="${CARGO_TARGET_DIR:-target}/lint"
# Inputs a crate reads outside its own folder and its workspace dependencies.
declare -A extra_inputs=([mtg-protocol]="web/src/protocol")
declare -A crate_dir=() crate_deps=()
all_crates=()
slow_file="scripts/slow-tests.txt"
slow_limit=5
slice_file="scripts/seed-slices.txt"
gate_slices=4
# A seeded suite on the slice list may hold tests up to this many seconds; the gate runs a quarter of them.
slice_limit=20

# --- Crate graph -------------------------------------------------------------------------------------------------

# Lines "<crate> <dir relative to the root> <workspace deps, comma-separated>" from `cargo metadata`.
crate_graph() {
  cargo metadata --no-deps --format-version 1 --offline |
    jq -r '.workspace_root as $root | [.packages[].name] as $members | .packages[]
      | [.name, (.manifest_path | ltrimstr($root + "/") | rtrimstr("/Cargo.toml")),
         ([.dependencies[].name | select(IN($members[]))] | unique | join(","))] | join(" ")'
}

load_graph() {
  local name dir deps
  while read -r name dir deps; do
    crate_dir[$name]="$dir"
    crate_deps[$name]="$deps"
    all_crates+=("$name")
  done < <(crate_graph)
}

# --- Selection ---------------------------------------------------------------------------------------------------

declare -A hit=() input_hit=()
select_all=0 web_sel=none gate=0

# classify <path>: mark what a changed file can break. The gate leaves the check scripts to the script tests.
classify() {
  local f="$1" name
  # A crate whose tests read the file (extra_inputs) is tested; its dependents do not read it.
  for name in "${!extra_inputs[@]}"; do
    [[ "$f" != "${extra_inputs[$name]}"/* ]] || input_hit[$name]=1
  done
  case "$f" in
    scripts/check.sh | scripts/lib/check-*.sh) ((gate)) || select_all=1 ;;
    Cargo.toml | Cargo.lock | rust-toolchain | rust-toolchain.toml | .cargo/*) select_all=1 ;;
    .sqlx/* | docker-compose.yml) hit[mtg-db]=1 ;;
    package.json | pnpm-lock.yaml | pnpm-workspace.yaml | web/src/protocol/generated/* | web/package.json | \
      web/pnpm-lock.yaml | web/vite.config.ts | web/tsconfig*.json | web/src/test-setup.ts) web_sel=full ;;
    web/*) [[ "$web_sel" == full ]] || web_sel=changed ;;
    crates/*)
      for name in "${all_crates[@]}"; do
        [[ "$f" == "${crate_dir[$name]}"/* ]] && hit[$name]=1 && return
      done
      select_all=1
      ;;
  esac
}

# close_over_dependents: add every crate that depends on a selected crate, until nothing changes.
close_over_dependents() {
  local grew=1 name dep
  while ((grew)); do
    grew=0
    for name in "${all_crates[@]}"; do
      [[ -v hit[$name] ]] && continue
      for dep in ${crate_deps[$name]//,/ }; do
        if [[ -v hit[$dep] ]]; then
          hit[$name]=1 grew=1
          break
        fi
      done
    done
  done
}

# card_crates_hit: the crates of card_crates that a selected crate can change, one per line.
card_crates_hit() {
  local name dep
  for name in $card_crates; do
    for dep in $(closure "$name"); do
      [[ ! -v hit[$dep] ]] || { echo "$name" && break; }
    done
  done
}

# runs_whole <crate>: a release runs every test of the crate, the slow list too.
runs_whole() { [[ "${mode:-}" == release && "$card_crates" == *" $1 "* ]]; }

# test_kind_of <crate>: the stamp a pass of its tests leaves: `test` for every test, `gate-test` for a part.
test_kind_of() { if runs_whole "$1"; then echo test; else echo "$test_kind"; fi; }

# closure <crate>: the crate and its workspace dependencies, transitively, one per line.
closure() {
  local -A seen=()
  local todo=("$1") name dep
  while ((${#todo[@]})); do
    name="${todo[-1]}"
    unset 'todo[-1]'
    [[ -v seen[$name] ]] && continue
    seen[$name]=1
    for dep in ${crate_deps[$name]//,/ }; do todo+=("$dep"); done
  done
  printf '%s\n' "${!seen[@]}" | sort
}

# --- Content keys and stamps -------------------------------------------------------------------------------------

stamp_file="${MTG_CHECK_STAMPS:-${XDG_CACHE_HOME:-$HOME/.cache}/mtg-check/stamps}"
declare -A tree_cache=()
rust_tc="" node_v=""

# snapshot_tree: the git tree of the working directory (tracked and untracked files, not ignored ones), clean or not.
snapshot_tree() {
  local idx rc=0
  if [[ -z "$(git status --porcelain)" ]]; then
    git rev-parse 'HEAD^{tree}'
    return
  fi
  idx=$(mktemp "${TMPDIR:-/tmp}/mtg-check-index.XXXXXX")
  cp "${GIT_INDEX_FILE:-$(git rev-parse --path-format=absolute --git-path index)}" "$idx"
  GIT_INDEX_FILE="$idx" git add -A >/dev/null 2>&1 && GIT_INDEX_FILE="$idx" git write-tree || rc=1
  rm -f "$idx"
  return "$rc"
}

# tree_at <rev> <path>: the git object id of a path in a commit or tree, "-" when it is missing (sets REPLY).
tree_at() {
  local k="$1:$2"
  if [[ ! -v tree_cache[$k] ]]; then
    tree_cache[$k]=$(git rev-parse --verify --quiet "$k" 2>/dev/null || echo -)
  fi
  REPLY="${tree_cache[$k]}"
}

# key_paths <kind> <crate>: the paths whose content decides a phase result.
key_paths() {
  local kind="$1" name="${2:-}" dep
  case "$kind" in
    web*) printf '%s\n' web package.json pnpm-lock.yaml pnpm-workspace.yaml ;;
    *)
      printf '%s\n' Cargo.toml Cargo.lock rust-toolchain.toml clippy.toml .cargo
      for dep in $(closure "$name"); do echo "${crate_dir[$dep]}"; done
      [[ -z "${extra_inputs[$name]:-}" ]] || echo "${extra_inputs[$name]}"
      [[ "$pg_crates" != *" $name "* ]] || printf '%s\n' .sqlx docker-compose.yml
      [[ "$kind" != gate-test ]] || printf '%s\n' "$slow_file" "$slice_file"
      ;;
  esac
}

# tool_id <kind>: the version of the tool that runs the phase (sets REPLY).
tool_id() {
  case "$1" in
    web*) node_v="${node_v:-$(node -v 2>/dev/null || echo none)}" && REPLY="node-$node_v" ;;
    *) rust_tc="${rust_tc:-$(rustc -V | tr ' ' '_')}" && REPLY="$rust_tc" ;;
  esac
}

# stamp_line <rev> <kind> <name>: sets REPLY to "<kind>:<name> <key>", the key hashing the content that decides the
# phase. It runs in the calling shell so that the git and tool lookups stay cached.
stamp_line() {
  local rev="$1" kind="$2" name="$3" data path
  tool_id "$kind"
  data="$kind $name $REPLY"$'\n'
  for path in $(key_paths "$kind" "$name"); do
    tree_at "$rev" "$path"
    data+="$path $REPLY"$'\n'
  done
  REPLY="$kind:$name $(sha256sum <<<"$data" | cut -c1-40)"
}

# --- Slow tests --------------------------------------------------------------------------------------------------

# slow_entries: the names in the slow-test list (substrings of test paths), without comments and blank lines.
slow_entries() {
  sed -e 's/#.*//' -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' "$slow_file" | grep -v '^$' || true
}

# slow_skip_args: the `--skip <name>` arguments of a test binary for the slow list, one word per line.
slow_skip_args() {
  slow_entries | awk '{ print "--skip"; print $0 }'
}

# --- Seed slices -------------------------------------------------------------------------------------------------

# seed_slice <mode> [commit]: sets REPLY to the seed slice of the run, "k/n" (1 <= k <= n) or "all". MTG_SEED_SLICE
# names it; else the gate takes slice (commit mod gate_slices) + 1 of the commit (default HEAD), so successive commits
# cover every slice and a rerun on one commit runs the same tests, and every other mode runs all. Fails on a bad value.
seed_slice() {
  local spec="${MTG_SEED_SLICE:-}" rev="${2:-HEAD}" sha k n
  if [[ -z "$spec" ]]; then
    if [[ "$1" != gate ]]; then
      REPLY=all
      return 0
    fi
    sha=$(git rev-parse --verify --quiet "$rev^{commit}" 2>/dev/null || echo 0)
    spec="$((16#${sha:0:7} % gate_slices + 1))/$gate_slices"
  fi
  if [[ "$spec" == all ]]; then
    REPLY=all
    return 0
  fi
  if [[ ! "$spec" =~ ^([0-9]+)/([0-9]+)$ ]]; then
    echo "MTG_SEED_SLICE must be all or k/n with 1 <= k <= n, not: $spec" >&2
    return 1
  fi
  k=$((10#${BASH_REMATCH[1]})) n=$((10#${BASH_REMATCH[2]}))
  if ((k < 1 || k > n)); then
    echo "MTG_SEED_SLICE must be all or k/n with 1 <= k <= n, not: $spec" >&2
    return 1
  fi
  REPLY="$k/$n"
}

# slice_entries: the lines "<unit> [<test path prefix>|!<test path prefix>]" of the slice list, without comments and
# blank lines. A unit alone slices all its tests, a prefix the tests that start with it, and `!` keeps those whole.
slice_entries() {
  [[ -f "$slice_file" ]] || return 0
  sed -e 's/#.*//' -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' "$slice_file" | grep -v '^$' || true
}

# sliced_unit <unit>: the unit has tests on the slice list.
sliced_unit() {
  slice_entries | awk -v u="$1" '$1 == u { found = 1 } END { exit !found }'
}

# slice_tests <unit> <k/n> <skip substrings, one per line>: of the test names on stdin, those this slice runs: a name
# a skip substring matches is left out, and a name the slice list gives the unit is kept when a hash of the name
# falls in slice k of n. Each case of a table hashes on its own, so a slice holds about 1/n of every listed suite.
slice_tests() {
  local k="${2%/*}" n="${2#*/}"
  awk -v unit="$1" -v k="$k" -v n="$n" -v skips="$3" -v entries="$(slice_entries)" '
    BEGIN {
      ns = split(skips, s, "\n")
      ne = split(entries, line, "\n")
      np = nx = 0
      for (i = 1; i <= ne; i++) {
        m = split(line[i], w, /[[:space:]]+/)
        if (w[1] != unit) continue
        if (m > 1 && substr(w[2], 1, 1) == "!") x[++nx] = substr(w[2], 2)
        else p[++np] = (m > 1 ? w[2] : "")
      }
      for (c = 32; c < 127; c++) ord[sprintf("%c", c)] = c
    }
    {
      for (i = 1; i <= ns; i++) if (s[i] != "" && index($0, s[i])) next
      sliced = 0
      for (i = 1; i <= np; i++) if (index($0, p[i]) == 1) sliced = 1
      for (i = 1; i <= nx; i++) if (index($0, x[i]) == 1) sliced = 0
      if (sliced) {
        h = 0
        for (j = 1; j <= length($0); j++) h = (h * 31 + ord[substr($0, j, 1)]) % 1000003
        if (h % n != k - 1) next
      }
      print
    }'
}

# --- Shards ------------------------------------------------------------------------------------------------------

# A binary whose recorded tests add up to shard_min seconds or more runs as shards: processes of about shard_target
# test-seconds each, so its long tests start first and its tail spreads over the free threads.
shard_min="${MTG_SHARD_MIN:-120}"
shard_target="${MTG_SHARD_TARGET:-240}"
# A test without a recorded time counts this many seconds.
shard_unknown=0.01

# history_total <unit> <history file>: the recorded test-seconds of the unit, rounded down.
history_total() {
  [[ -s "$2" ]] || {
    echo 0
    return
  }
  awk -F'\t' -v u="$1" '$1 == u { s += $3 } END { printf "%d\n", s }' "$2"
}

# shard_plan <unit> <history file> <target>: of the test names on stdin, lines "<shard>\t<seconds of the shard>\t<name>":
# the longest test first, each into the shard with the least seconds (shard 1 the heaviest), as many shards as the
# total takes at <target> seconds each; a test over the target fills a shard alone.
shard_plan() {
  local unit="$1" history="$2" target="$3"
  [[ -f "$history" ]] || history=/dev/null
  awk -F'\t' -v u="$unit" -v d="$shard_unknown" -v h="$history" '
    FILENAME == h { if ($1 == u) s[$2] = $3; next }
    $0 != "" { printf "%s\t%s\n", (($0 in s) ? s[$0] : d), $0 }' "$history" - |
    sort -t$'\t' -k1,1gr -k2,2 |
    awk -F'\t' -v target="$target" '
      { t[NR] = $1; name[NR] = $2; total += $1 }
      END {
        n = int(total / target) + (total % target > 0 ? 1 : 0)
        if (n < 1) n = 1
        if (n > NR) n = NR
        for (i = 1; i <= NR; i++) {
          k = 1
          for (j = 2; j <= n; j++) if (load[j] < load[k]) k = j
          load[k] += t[i]
          at[i] = k
        }
        # Number the shards heaviest first.
        for (j = 1; j <= n; j++) {
          r = 1
          for (m = 1; m <= n; m++) if (load[m] > load[j] || (load[m] == load[j] && m < j)) r++
          rank[j] = r
        }
        for (i = 1; i <= NR; i++) printf "%d\t%.1f\t%s\n", rank[at[i]], load[at[i]], name[i]
      }'
}

# judging_secs_file: "<test>\t<seconds>" of the tests that keep their verdicts on cards, by the last run that judged most
# of them (`crates/mtg-cards/tests/it/common/kept.rs`).
judging_secs_file() {
  echo "${MTG_VERDICTS_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/mtg-check/verdicts}/judging-secs"
}

# record_test_secs <history file> <unit>=<libtest log>...: keep the seconds of every test that passed in the logs
# (tests under half a second are dropped, so the file holds the ones that weigh); the other entries stay. A test that
# keeps its verdicts counts what it takes to judge the cards, also when this run found the verdicts kept: the shards are
# cut before anyone knows which it will be.
record_test_secs() {
  local history="$1" arg tmp judging
  judging=$(judging_secs_file)
  [[ -f "$judging" ]] || judging=/dev/null
  shift
  mkdir -p "$(dirname "$history")"
  touch "$history"
  tmp=$(mktemp "$history.XXXXXX")
  for arg in "$@"; do
    awk -v u="${arg%%=*}" '/^test .* \.\.\. ok <[0-9.]+s>$/ { t = $NF; gsub(/[<>s]/, "", t); printf "%s\t%s\t%s\n", u, $2, t }' \
      "${arg#*=}"
  done >"$tmp.new"
  awk -F'\t' -v new="$tmp.new" -v judging="$judging" '
    FILENAME == judging { judged[$1] = $2; next }
    FILENAME == new { ran[$1 "\t" $2] = ($2 in judged && judged[$2] + 0 > $3 + 0) ? judged[$2] : $3; next }
    !(($1 "\t" $2) in ran) { print }
    END { for (k in ran) if (ran[k] + 0 >= 0.5) print k "\t" ran[k] }' "$judging" "$tmp.new" "$history" >"$tmp"
  rm -f "$tmp.new"
  mv "$tmp" "$history"
}

# --- Thread budget -----------------------------------------------------------------------------------------------

# thread_share <cores> <checks running>: the threads one check may use at once, at least 4.
thread_share() {
  local runs=$(($2 > 0 ? $2 : 1)) share
  share=$(($1 / runs))
  echo $((share < 4 ? 4 : share))
}

# unit_threads <free threads> <binaries waiting>: the test threads of the next binary, a third of the free ones while
# three or more wait (the biggest binary comes first and takes the most), between 2 and 12.
unit_threads() {
  local t=$(($1 / ($2 < 3 ? ($2 > 0 ? $2 : 1) : 3)))
  echo $((t < 2 ? 2 : t > 12 ? 12 : t))
}

# expected_threads <free threads> <seconds of the binary> <seconds of every binary waiting>: the test threads of a
# binary whose last run is known, its share of the waiting work (rounded up), between 2 and 12. The binary that took
# longest takes the most, so it does not run on a few threads after the others are done.
expected_threads() {
  local t=$((($1 * $2 + $3 - 1) / ($3 > 0 ? $3 : 1)))
  echo $((t < 2 ? 2 : t > 12 ? 12 : t))
}

# seed_threads <free threads> <seconds of the campaign>: the threads of a shard of one seeded campaign, about one per
# 90 s of its last run, between 2 and 8 and within the free threads (at least 2).
seed_threads() {
  local t=$((($2 + 89) / 90))
  ((t <= 8)) || t=8
  ((t <= $1)) || t=$1
  echo $((t < 2 ? 2 : t))
}

# lint_jobs <threads of the check> <mode>: the compile jobs of clippy: a third while a test build runs beside it (its
# crates wait for each other, so more would idle), the whole share in `fast`, which builds nothing else.
lint_jobs() {
  local t=$(($1 / 3))
  [[ "$2" != fast ]] || t=$1
  echo $((t < 1 ? 1 : t))
}

# --- Memory budget -----------------------------------------------------------------------------------------------

# A unit without a record counts this much memory, in MiB.
unit_memory_unknown=1024

# memory_share <MiB of the computer> <checks running>: the memory the units of one check may take together: four fifths
# of the computer's, split among the checks.
memory_share() {
  echo $(($1 * 4 / 5 / ($2 > 0 ? $2 : 1)))
}

# total_memory: the memory of the computer in MiB (MTG_TEST_MEMORY replaces it).
total_memory() {
  local kb
  if [[ -n "${MTG_TEST_MEMORY:-}" ]]; then
    echo "$MTG_TEST_MEMORY"
    return
  fi
  kb=$(sed -n 's/^MemTotal: *\([0-9]*\) kB$/\1/p' /proc/meminfo 2>/dev/null) || kb=""
  echo $((${kb:-16777216} / 1024))
}
