#!/usr/bin/env bash
# shellcheck disable=SC2034,SC2154 # the libraries share globals with check.sh
# Run side of scripts/check.sh: the thread budget shared by the checks that run at once, and the scheduler that runs
# test binaries (units) side by side, goes on after a failure (stop_early ends the run at the first), names everything
# that is red at the end and keeps the output short.
# Sourced by check.sh after check-plan.sh. A caller may define `on_unit_ok <unit>` and `on_unit_end <unit>`.

lease_dir="${MTG_CHECK_LEASES:-${XDG_RUNTIME_DIR:-/tmp}/mtg-check-leases}"
pg_lock="${TMPDIR:-/tmp}/mtg-pg-tests.lock"
test_timeout="${MTG_TEST_TIMEOUT:-40}"
web_threads=4
# stop_early: the first failure ends the run (`--stop`) instead of the last unit.
stop_early=0

# --- Thread budget -----------------------------------------------------------------------------------------------

# take_lease: count this check as running until it exits (a lock on fd 7, closed for the children).
take_lease() {
  command -v flock >/dev/null || return 0
  mkdir -p "$lease_dir"
  exec 7>"$lease_dir/run.$$"
  flock -n 7 || true
}

# drop_lease: stop counting this check as running while it only waits (closing fd 7 releases the lock).
drop_lease() { exec 7>&- 2>/dev/null || true; }

# running_checks: how many checks hold a lease, this one included; leases of dead checks are removed.
running_checks() {
  local f n=0
  if command -v flock >/dev/null; then
    for f in "$lease_dir"/run.*; do
      [[ -e "$f" ]] || continue
      if flock -n "$f" true 2>/dev/null; then rm -f "$f"; else n=$((n + 1)); fi
    done
  fi
  echo $((n > 0 ? n : 1))
}

# current_share: the threads this check may use now (MTG_TEST_THREADS replaces the core count).
current_share() {
  thread_share "${MTG_TEST_THREADS:-$(nproc 2>/dev/null || echo 4)}" "$(running_checks)"
}

# --- Postgres ----------------------------------------------------------------------------------------------------

# `sqlx::test` names a test database after the test path alone, so two runs of one test on one server drop each
# other's database. In `own` mode every Postgres unit gets a throwaway server of its own and runs without the lock;
# in `shared` mode (no docker, or MTG_PG_SHARED set) the units share DATABASE_URL one at a time under the lock.
pg_mode=shared pg_label=""
pg_image="${MTG_PG_IMAGE:-postgres:17}"

# pg_pick_mode: own servers when docker answers and MTG_PG_SHARED is unset.
pg_pick_mode() {
  pg_mode=shared
  if [[ -z "${MTG_PG_SHARED:-}" ]] && command -v docker >/dev/null && docker info >/dev/null 2>&1; then pg_mode=own; fi
}

# pg_start: start a throwaway server for one unit and print "<container> <DATABASE_URL>". It keeps its data in memory
# and stops itself after the run cap plus ten minutes, so a check killed outright leaves nothing behind for long.
pg_start() {
  local id addr limit i
  limit=$(awk -v m="$test_timeout" 'BEGIN { printf "%d", m * 60 + 600 }')
  # Docker can lose a race for the host port under load ("failed to set up container networking"); try again.
  for ((i = 0; i < 3; i++)); do
    id=$(docker run -d --rm --label "$pg_label" --tmpfs /var/lib/postgresql/data -p 127.0.0.1::5432 \
      -e POSTGRES_USER=magic -e POSTGRES_PASSWORD=magic -e POSTGRES_DB=magic \
      --entrypoint timeout "$pg_image" "$limit" docker-entrypoint.sh postgres \
      -c fsync=off -c synchronous_commit=off -c full_page_writes=off) && break
    id=""
    sleep 1
  done
  [ -n "$id" ] || return 1
  addr=$(docker port "$id" 5432/tcp | first 1)
  for ((i = 0; i < 300; i++)); do
    if docker exec "$id" pg_isready -q -h 127.0.0.1 -U magic 2>/dev/null; then
      echo "$id postgres://magic:magic@127.0.0.1:${addr##*:}/magic"
      return 0
    fi
    sleep 0.2
  done
  docker rm -f "$id" >/dev/null 2>&1
  return 1
}

# pg_stop <container>: remove one unit's server.
pg_stop() { docker rm -f "$1" >/dev/null 2>&1 || true; }

# pg_stop_all: remove every server this check started (also those of units killed while starting one).
pg_stop_all() {
  [[ "$pg_mode" == own && -n "$pg_label" ]] || return 0
  docker ps -aq --filter "label=$pg_label" | xargs -r docker rm -f >/dev/null 2>&1 || true
}

# --- Units -------------------------------------------------------------------------------------------------------

# A unit is one process: a test binary, the web checks or a phase of the check (clippy). Its words and environment are
# one entry per line.
declare -A u_kind=() u_dir=() u_cmd=() u_env=() u_need=() u_lock=() u_log=() u_start=() unit_secs=() running=()
# unit_rerun <unit>: the cargo command that runs one of its tests; unit_sliced <unit>: it ran a seed slice;
# u_expect <unit>: the seconds of its last passing run, when known.
# u_alone <unit>: it starts once nothing else runs, takes the whole share and nothing starts beside it.
# u_mem <binary>: the MiB its processes took at most in earlier runs; u_pid <unit>: its process group.
# u_seeds <unit>: a shard of one seeded campaign, whose threads play its seeds (MTG_SEED_WORKERS).
declare -A unit_rerun=() unit_sliced=() u_expect=() u_alone=() u_seeds=() u_mem=() u_pid=()
# A binary that runs as shards (units "<binary>#<k>"): shard_total <binary> its shards, shard_left those still to end,
# shard_first when its first one started.
declare -A shard_total=() shard_left=() shard_first=() shard_secs=()
# What is red: red_phases the phases that failed outside the units, red_units the units, in the order they ended;
# unit_red <unit>, shard_red <binary>: it failed, or one of its shards did.
red_phases=() red_units=()
declare -A unit_red=() shard_red=()
queue=()
# lock_held: the units running under the Postgres lock, all shards of lock_base: shards of one binary hold different
# tests, so their databases never meet and they share one hold of the lock.
# mem_used: the MiB the running units are expected to take.
mem_used=0
used=0 lock_held=0 lock_base="" tick_pid="" run_dir="" pg_fd_open=0

init_units() {
  run_dir=$(mktemp -d "${TMPDIR:-/tmp}/mtg-check-run.XXXXXX")
  pg_label="mtg-check.run=${run_dir##*/}"
  if command -v flock >/dev/null; then
    exec 9>"$pg_lock"
    pg_fd_open=1
  fi
  load_unit_mem
  watch_memory
}

# unit_mem_file: the most memory of each binary's processes, "<binary> <MiB>", by its last run.
unit_mem_file="${stamp_file%/*}/unit-mem"

load_unit_mem() {
  local name mib
  [[ -s "$unit_mem_file" ]] || return 0
  while read -r name mib; do u_mem[$name]="$mib"; done <"$unit_mem_file"
}

# watch_memory: keep the highest resident memory of each process group in "$run_dir/mem" ("<group> <KiB>"), looked at
# every two seconds until the run directory is gone. It is no child of this shell: `wait -n` would wait for it.
watch_memory() {
  command -v ps >/dev/null || return 0
  ( (
    while [[ -d "$run_dir" ]]; do
      touch "$run_dir/mem" 2>/dev/null || exit 0
      ps -e -o pgid=,rss= | awk -v old="$run_dir/mem" '
        BEGIN { while ((getline line < old) > 0) { split(line, w, " "); most[w[1]] = w[2] } }
        { now[$1] += $2 }
        END { for (g in now) if (now[g] > most[g] + 0) most[g] = now[g]; for (g in most) print g, most[g] }' \
        >"$run_dir/mem.new" 2>/dev/null && mv "$run_dir/mem.new" "$run_dir/mem" 2>/dev/null
      sleep 2
    done
  ) </dev/null >/dev/null 2>&1 7>&- 9>&- &)
}

# drop_run_dir: remove the run directory, which ends watch_memory; again when that one wrote meanwhile.
drop_run_dir() {
  [[ -n "$run_dir" ]] || return 0
  rm -rf "$run_dir" 2>/dev/null || { sleep 0.2 && rm -rf "$run_dir"; } || true
}

# record_unit_mem: remember the memory each unit took; a binary in shards keeps that of its largest shard.
record_unit_mem() {
  local name group kib base
  local -A kibs=() most=()
  [[ -s "$run_dir/mem" ]] || return 0
  while read -r group kib; do kibs[$group]="$kib"; done <"$run_dir/mem"
  for name in "${!u_pid[@]}"; do
    base="${name%%#*}" kib="${kibs[${u_pid[$name]}]:-0}"
    ((kib / 1024 <= ${most[$base]:-0})) || most[$base]=$((kib / 1024))
  done
  for name in "${!most[@]}"; do u_mem[$name]="${most[$name]}"; done
  mkdir -p "${unit_mem_file%/*}"
  for name in "${!u_mem[@]}"; do echo "$name ${u_mem[$name]}"; done | sort >"$unit_mem_file.$$" &&
    mv "$unit_mem_file.$$" "$unit_mem_file"
}

# unit_memory <unit>: the MiB to expect of it (sets REPLY).
unit_memory() { REPLY="${u_mem[${1%%#*}]:-$unit_memory_unknown}"; }

# keep_logs: copy the logs of the units into MTG_CHECK_LOGS when it is set (the seconds of every test of a run).
keep_logs() {
  [[ -n "${MTG_CHECK_LOGS:-}" && -n "$run_dir" && -d "$run_dir" ]] || return 0
  mkdir -p "$MTG_CHECK_LOGS" && cp "$run_dir"/*.log "$MTG_CHECK_LOGS"/ 2>/dev/null || true
}

# add_unit <name> <kind: tests|pg|web|phase> <dir> <threads> <env lines> <command words, one per line>
add_unit() {
  local name="$1"
  u_kind[$name]="$2" u_dir[$name]="$3" u_need[$name]="$4" u_env[$name]="$5" u_cmd[$name]="$6"
  u_lock[$name]=0
  [[ "$2" != pg || "$pg_mode" == own ]] || u_lock[$name]=1
  u_log[$name]="$run_dir/${name//[^A-Za-z0-9_.-]/_}.log"
  queue+=("$name")
}

# launch_unit <name> <threads>: start the unit in its own process group under the run cap; the exit code lands in
# "<log>.rc". Fds 7 and 9 are closed for the children, so a test left behind keeps neither lease nor lock.
launch_unit() {
  local name="$1" threads="$2" pid log="${u_log[$1]}"
  local -a words envs limit=()
  mapfile -t words < <(printf '%s' "${u_cmd[$name]}" | sed '/^$/d')
  mapfile -t envs < <(printf '%s' "${u_env[$name]}" | sed '/^$/d')
  # `--foreground` keeps the test binary in the unit's process group, so one kill reaches it.
  command -v timeout >/dev/null && limit=(timeout --foreground --signal=KILL "${test_timeout}m")
  set -m
  (
    cd "${u_dir[$name]}" || exit 1
    rc=0 server=""
    if [[ "${u_kind[$name]}" == pg && "$pg_mode" == own ]]; then
      server=$(pg_start) || {
        echo "could not start a Postgres server ($pg_image)"
        echo 1 >"$log.rc"
        exit 1
      }
      envs+=("DATABASE_URL=${server#* }")
    fi
    if ((${u_seeds[$name]:-0})); then
      envs=("RUST_TEST_THREADS=1" "MTG_SEED_WORKERS=$threads" "${envs[@]}")
    else
      envs=("RUST_TEST_THREADS=$threads" "${envs[@]}")
    fi
    "${limit[@]}" env "${envs[@]}" "${words[@]}" || rc=$?
    [[ -z "$server" ]] || pg_stop "${server%% *}"
    echo "$rc" >"$log.rc"
    exit "$rc"
  ) >"$log" 2>&1 7>&- 9>&- &
  pid=$!
  set +m
  running[$pid]="$name"
  u_pid[$name]=$pid
  unit_memory "$name"
  mem_used=$((mem_used + REPLY))
  u_start[$name]=$SECONDS
  [[ "$name" != *"#"* || -v shard_first[${name%%#*}] ]] || shard_first[${name%%#*}]=$SECONDS
  used=$((used + u_need[$name]))
}

# start_ready: start the queued units that fit the thread share and the memory (a unit that needs the Postgres lock waits for it; one
# that runs alone waits until no other runs or can start, and holds back the rest).
start_ready() {
  local share free left=0 name need rest=() blocked=0 secs_left=0 expect lone=0 pid order=() alone=() memory
  share=$(current_share)
  memory=$(memory_share "$(total_memory)" "$(running_checks)")
  for pid in "${!running[@]}"; do ((!${u_alone[${running[$pid]}]:-0})) || lone=1; done
  for name in "${queue[@]}"; do
    if ((${u_alone[$name]:-0})); then
      alone+=("$name")
      continue
    fi
    order+=("$name")
    left=$((left + 1))
    secs_left=$((secs_left + ${u_expect[$name]:-0}))
  done
  for name in "${order[@]}" "${alone[@]}"; do
    if ((lone)) || { ((${u_alone[$name]:-0})) && ((${#running[@]} > 0)); }; then
      rest+=("$name")
      continue
    fi
    free=$((share - used))
    need="${u_need[$name]}"
    expect="${u_expect[$name]:-0}"
    if ((${u_alone[$name]:-0})); then
      need="${RUST_TEST_THREADS:-$share}" expect=0
      left=$((left + 1))
    elif [[ "$need" == auto && -n "${RUST_TEST_THREADS:-}" ]]; then
      need="$RUST_TEST_THREADS"
    elif [[ "$need" == auto ]] && ((expect > 0)); then
      need=$(expected_threads "$free" "$expect" "$secs_left")
      ((!${u_seeds[$name]:-0})) || need=$(seed_threads "$free" "$expect")
    elif [[ "$need" == auto ]]; then
      need=$(unit_threads "$free" "$left")
    fi
    left=$((left - 1))
    secs_left=$((secs_left - expect))
    unit_memory "$name"
    if ((${#running[@]} > 0 && (need > free || mem_used + REPLY > memory))); then
      rest+=("$name")
      continue
    fi
    if ((u_lock[$name])); then
      if { ((lock_held)) && [[ "$lock_base" != "${name%%#*}" || "$name" != *"#"* ]]; } ||
        { ((!lock_held && pg_fd_open)) && ! flock -n 9; }; then
        rest+=("$name")
        blocked=1
        continue
      fi
      lock_held=$((lock_held + 1)) lock_base="${name%%#*}"
    fi
    u_need[$name]="$need"
    launch_unit "$name" "$need"
    ((!${u_alone[$name]:-0})) || lone=1
  done
  queue=("${rest[@]}")
  if ((blocked && ${#running[@]} > 0)) && [[ -z "$tick_pid" ]]; then
    sleep 1 &
    tick_pid=$!
  fi
}

# shard_done <unit>: fails for a unit that is no shard; for a shard prints the line of its binary once its last shard
# ended ("<binary> ok (<seconds since its first shard started>s, <n> shards)", or FAILED when one of them failed) and
# nothing before.
shard_done() {
  local base="${1%%#*}" word=ok
  [[ "$1" == *"#"* ]] || return 1
  shard_left[$base]=$((${shard_left[$base]:-1} - 1))
  ((shard_left[$base] > 0)) && return 0
  [[ ! -v shard_red[$base] ]] || word=FAILED
  shard_secs[$base]=$((SECONDS - ${shard_first[$base]:-$SECONDS}))
  echo "[${u_kind[$1]}] $base $word (${shard_secs[$base]}s, ${shard_total[$base]:-1} shards)"
}

# finished_unit <pid> <exit code>: record a finished unit; a failure is kept for the end, or stops the run (stop_early).
finished_unit() {
  # `took`, for a local `secs` would hide the table of that name `on_unit_end` writes in `check.sh`.
  local pid="$1" rc="$2" name took
  name="${running[$pid]}"
  unset "running[$pid]"
  took=$((SECONDS - u_start[$name]))
  used=$((used - u_need[$name]))
  unit_memory "$name"
  mem_used=$((mem_used - REPLY))
  if ((u_lock[$name])); then
    lock_held=$((lock_held - 1))
    if ((lock_held <= 0)); then
      ((!pg_fd_open)) || flock -u 9
      lock_held=0 lock_base=""
    fi
  fi
  unit_secs[$name]="$took"
  if ((rc != 0)); then
    unit_red[$name]=1
    red_units+=("$name")
    [[ "$name" != *"#"* ]] || shard_red[${name%%#*}]=1
    unit_failed "$name" "$rc" "$took"
    shard_done "$name" || true
    if ((stop_early)); then
      kill_units
      report_red
      exit 1
    fi
  else
    shard_done "$name" || echo "[${u_kind[$name]}] $name ok (${took}s)"
    if declare -F on_unit_ok >/dev/null; then on_unit_ok "$name"; fi
  fi
  if declare -F on_unit_end >/dev/null; then on_unit_end "$name"; fi
}

# reap_done: take in the units that finished while the caller ran something else.
reap_done() {
  local pid log
  for pid in "${!running[@]}"; do
    log="${u_log[${running[$pid]}]}"
    [[ -s "$log.rc" ]] || continue
    wait "$pid" 2>/dev/null || true
    finished_unit "$pid" "$(<"$log.rc")"
  done
}

# kill_units: stop every running unit with its children and wait for them.
kill_units() {
  local pid
  for pid in "${!running[@]}"; do kill -KILL -- "-$pid" 2>/dev/null || true; done
  [[ -z "$tick_pid" ]] || kill "$tick_pid" 2>/dev/null || true
  for pid in "${!running[@]}"; do
    wait "$pid" 2>/dev/null || true
    unset "running[$pid]"
  done
  tick_pid=""
}

# failed_tests <log>: the names of the tests that failed in a libtest log.
failed_tests() {
  sed -n 's/^test \(.*\) \.\.\. FAILED\( <[0-9.]*s>\)\{0,1\}$/\1/p' "$1"
}

# unverdicted_tests <unit>: the tests the unit was to run that have no verdict in its log, because its process ended
# before them (a crash, the memory, the run cap); nothing for a process that came to its end.
unverdicted_tests() {
  local name="$1" log="${u_log[$1]}"
  local -a words
  [[ "${u_kind[$name]}" == tests || "${u_kind[$name]}" == pg ]] || return 0
  ! grep -q '^test result: ' "$log" || return 0
  mapfile -t words < <(printf '%s' "${u_cmd[$name]:-}" | sed '/^$/d')
  [[ "${words[1]:-}" == -Z ]] || return 0
  "${words[0]}" --list --format terse "${words[@]:4}" 2>/dev/null | sed -n 's/: test$//p' |
    awk -v log_file="$log" '
      BEGIN { while ((getline line < log_file) > 0)
        if (match(line, /^test .* \.\.\. (ok|FAILED|ignored)/)) { split(line, w, " "); done[w[2]] = 1 } }
      !($0 in done)'
}

# failed_specs <log>: the tests vitest names as failed.
failed_specs() { sed -e 's/\x1b\[[0-9;]*m//g' "$1" | sed -n 's/^ *FAIL  *//p' | sort -u; }

# unit_failed <name> <exit code> <seconds>: show what the failed unit printed.
unit_failed() {
  local name="$1" rc="$2" secs="$3" log="${u_log[$1]}" limit_secs kind="${u_kind[$1]}"
  limit_secs=$(awk -v m="$test_timeout" 'BEGIN { printf "%d", m * 60 }')
  echo "[$kind] $name FAILED (${secs}s)"
  if ((rc == 124 || rc == 137)) && ((secs >= limit_secs - 2)); then
    echo "[$kind] $name exceeded $test_timeout minutes: a hung test; running for over 60 seconds when it was killed:"
    sed -n 's/.*test \([^ ]*\) has been running for over 60 seconds.*/  \1/p' "$log" | sort -u
  elif [[ "$kind" == phase ]]; then
    first 200 <"$log"
  elif grep -q '^failures:$' "$log"; then
    sed -n '/^failures:$/,$p' "$log" | first 80
  else
    tail -n 40 "$log"
  fi
}

# report_red: everything that failed: the phases, then each failed test of each unit by name, the tests that have no
# verdict because their process ended first, and the commands that run some of them again.
report_red() {
  local name list again=""
  ((${#red_phases[@]} + ${#red_units[@]} > 0)) || return 0
  for name in "${red_phases[@]}"; do echo "failed: $name"; done
  for name in "${red_units[@]}"; do
    [[ "${u_kind[$name]}" != phase ]] || echo "failed: $name"
  done
  list=$(for name in "${red_units[@]}"; do
    [[ "${u_kind[$name]}" != phase ]] || continue
    list=$(
      failed_tests "${u_log[$name]}"
      [[ "${u_kind[$name]}" != web ]] || failed_specs "${u_log[$name]}"
      unverdicted_tests "$name" | sed 's/$/ (no verdict: its process ended first)/'
    )
    sed "s/^/  ${name%%#*}: /" <<<"${list:-(see its output above)}"
  done)
  [[ -z "$list" ]] || printf 'failed tests:\n%s\n' "$list"
  for name in "${red_units[@]}"; do
    [[ -n "${unit_rerun[$name]:-}" ]] || continue
    again+=$(failed_tests "${u_log[$name]}" | first 5 | sed "s|^|  ${unit_rerun[$name]} --exact |")$'\n'
  done
  again=$(sed '/^ *$/d' <<<"$again")
  if [[ -n "$again" ]]; then
    echo "rerun one (seeds are fixed, so it is the same run):"
    first 20 <<<"$again"
  fi
  for name in "${red_units[@]}"; do
    if [[ -n "${unit_sliced[$name]:-}" ]]; then
      echo "this run tested seed slice $seed_slice: MTG_SEED_SLICE=$seed_slice scripts/check.sh gate reruns the same tests"
      break
    fi
  done
}

# is_red: something failed.
is_red() { ((${#red_phases[@]} + ${#red_units[@]} > 0)); }

# reap_reported: take in the units (and the lock tick) whose processes are gone, with the exit code `wait` kept.
reap_reported() {
  local pid rc found=0
  if [[ -n "$tick_pid" ]] && ! kill -0 "$tick_pid" 2>/dev/null; then
    tick_pid="" found=1
  fi
  for pid in "${!running[@]}"; do
    kill -0 "$pid" 2>/dev/null && continue
    rc=0
    wait "$pid" 2>/dev/null || rc=$?
    found=1
    finished_unit "$pid" "$rc"
  done
  ((found)) || sleep 0.05
}

# finish_one: wait for any unit (or the lock tick) to end.
finish_one() {
  local pid="" rc=0
  wait -n -p pid || rc=$?
  if [[ -z "${pid:-}" ]]; then
    # A job the shell has already reported done is no longer one `wait -n` returns (127, the variable unset), but
    # `wait <pid>` still has its exit code.
    reap_reported
    return 0
  fi
  if [[ "$pid" == "$tick_pid" ]]; then
    tick_pid=""
  elif [[ -v running[$pid] ]]; then
    finished_unit "$pid" "$rc"
  fi
}

# run_units: run the queue and the units already started until all have ended.
run_units() {
  local wait_start
  while ((${#queue[@]} + ${#running[@]} > 0)); do
    reap_done
    start_ready
    if ((${#queue[@]} + ${#running[@]} == 0)); then break; fi
    if ((${#running[@]} == 0)); then
      # Only units that need the Postgres lock are left, and another check holds it.
      wait_start=$SECONDS
      drop_lease
      flock 9
      take_lease
      lock_held=0
      secs["lock wait"]=$((${secs["lock wait"]:-0} + SECONDS - wait_start))
      continue
    fi
    finish_one
  done
}

# slow_warnings <label> <log> [limit]: tests of a libtest log that took over the limit (default slow_limit) and match
# no slow-list entry.
slow_warnings() {
  local entries
  entries=$(slow_entries)
  awk -v label="$1" -v limit="${3:-$slow_limit}" -v entries="$entries" '
    BEGIN { n = split(entries, e, "\n") }
    /^test .* \.\.\. ok <[0-9.]+s>$/ {
      t = $NF; gsub(/[<>s]/, "", t)
      if (t + 0 <= limit) next
      for (i = 1; i <= n; i++) if (e[i] != "" && index($2, e[i])) next
      printf "  %s: %s %.1fs\n", label, $2, t
    }' "$2"
}

# first <n>: the first n lines of stdin. It reads to the end: `head` closes the pipe early, and under pipefail a long
# listing then ends the check with 141 (SIGPIPE) after every phase passed.
first() { awk -v n="$1" 'NR <= n'; }

# is_test_unit <unit>: it runs tests of a crate (neither the web checks nor a phase).
is_test_unit() { [[ "${u_kind[$1]:-}" != web && "${u_kind[$1]:-}" != phase ]]; }

# report_units: the slowest units and the tests over the limit that the slow list does not name.
report_units() {
  local name warn=""
  ((${#unit_secs[@]} > 0)) || return 0
  for name in "${!unit_secs[@]}"; do
    is_test_unit "$name" || continue
    if [[ -n "${unit_sliced[$name]:-}" ]]; then
      warn+=$(slow_warnings "$name" "${u_log[$name]}" "$slice_limit")$'\n'
    else
      warn+=$(slow_warnings "$name" "${u_log[$name]}")$'\n'
    fi
  done
  warn=$(printf '%s' "$warn" | sed '/^$/d' | awk '{ print $NF, $0 }' | sort -rn | first 20 | cut -d' ' -f2-)
  if [[ -n "$warn" ]]; then
    echo "warning: tests over ${slow_limit}s (${slice_limit}s in a sliced binary) that $slow_file does not name" \
      "(add them or make them faster):"
    echo "$warn"
  fi
  slowest_tests
  {
    for name in "${!unit_secs[@]}"; do [[ "$name" == *"#"* ]] || echo "${unit_secs[$name]} $name"; done
    for name in "${!shard_secs[@]}"; do echo "${shard_secs[$name]} $name"; done
  } | sort -rn |
    awk '{ printf "%s%s %ss", (NR > 1 ? ", " : "units: "), $2, $1 } END { print "" }'
}

# slowest_tests: the 20 slowest tests of every test binary that ran, slowest first.
slowest_tests() {
  local name list=""
  for name in "${!unit_secs[@]}"; do
    is_test_unit "$name" || continue
    list+=$(awk -v label="$name" '/^test .* \.\.\. ok <[0-9.]+s>$/ {
      t = $NF; gsub(/[<>s]/, "", t); printf "%s   %s: %s %.1fs\n", t, label, $2, t }' "${u_log[$name]}")$'\n'
  done
  list=$(printf '%s' "$list" | sed '/^$/d' | sort -rn | first 20 | cut -d' ' -f2-)
  [[ -z "$list" ]] || printf 'slowest tests:\n%s\n' "$list"
}
