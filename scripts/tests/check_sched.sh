#!/usr/bin/env bash
# shellcheck disable=SC2016 # the cases hand code to `eval` in single quotes
# Goal: the unit scheduler of `scripts/check.sh` runs binaries side by side within the thread budget, one Postgres unit
# at a time on the shared server or side by side on servers of their own, starts no more than the memory holds, goes on
# after a failure and names everything red last (or stops at the first), and kills a unit over the run cap.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=probe.bash
source scripts/tests/probe.bash
# shellcheck source=../lib/check-plan.sh
source scripts/lib/check-plan.sh
# shellcheck source=../lib/check-run.sh
source scripts/lib/check-run.sh
# shellcheck source=../lib/check-units.sh
source scripts/lib/check-units.sh
declare -A secs=()

lease_dir="$scratch/leases"
pg_lock="$scratch/pg.lock"
export MTG_TEST_THREADS=8 RUST_TEST_THREADS=2

# sched <script>: run the units a script adds in a subshell; sets out, rc and elapsed seconds.
sched() {
  local start=$SECONDS
  rc=0
  out=$(
    queue=() running=()
    run_dir=""
    init_units
    eval "$1"
    run_units
    record_unit_mem
    if is_red; then
      report_red
      exit 1
    fi
  ) 2>&1 || rc=$?
  elapsed=$((SECONDS - start))
}

# unit <name> <kind> <shell>: add a unit that runs a shell snippet.
unit() { add_unit "$1" "$2" "$scratch" auto "" "$(printf '%s\n' sh -c "$3")"; }

# A shell snippet that logs "<name> s", waits until <together> units have started (no unit ends before that many ran at
# once, whatever the machine's speed), pauses 0.2 s so that a unit that should have waited overlaps, and logs "<name> e".
work() {
  printf 'echo %s s >>%s; echo . >>%s; n=0; while [ "$(wc -l <%s)" -lt %s ] && [ $n -lt 1200 ]; do sleep 0.05; n=$((n + 1)); done; sleep 0.2; echo %s e >>%s' \
    "$1" "$scratch/events" "$scratch/arrived" "$scratch/arrived" "$2" "$1" "$scratch/events"
}
# reset: empty the events of the last case.
reset() { : >"$scratch/events" && : >"$scratch/arrived"; }
# peak: the most units that were running at once, from the events.
peak() { awk '$2 == "s" { n++; if (n > m) m = n } $2 == "e" { n-- } END { print m + 0 }' "$scratch/events"; }

reset
sched 'for i in 1 2 3 4 5 6; do unit u$i tests "$(work u$i 4)"; done'
check "budget: all ok" "$rc" 0
check "budget: share 8 of 2 threads runs four at once" "$(peak)" 4
check "budget: output" "$(grep -c '^\[tests\] u. ok (' <<<"$out")" 6

reset
MTG_TEST_THREADS=4 sched 'for i in 1 2 3 4; do unit u$i tests "$(work u$i 2)"; done'
check "budget: share 4 runs two at once" "$(peak)" 2

# Without a fixed thread count the first binary takes a third of the threads and the later ones less.
thr() { echo "echo \$RUST_TEST_THREADS >$scratch/thr.$1; sleep 0.3"; }
MTG_TEST_THREADS=24 sched 'unset RUST_TEST_THREADS; for i in 1 2 3 4 5 6 7; do unit u$i tests "$(thr u$i)"; done'
check "budget: threads taper" "$(cat "$scratch"/thr.u{1,2,3,4,5,6,7} | tr '\n' ' ')" "8 5 3 2 2 2 2 "

# With the seconds of their last runs known, each binary takes its share of the waiting work.
MTG_TEST_THREADS=24 sched 'unset RUST_TEST_THREADS; for i in 1 2 3; do unit u$i tests "$(thr u$i)"; done
  u_expect=([u1]=600 [u2]=300 [u3]=100)'
check "budget: threads follow the last seconds" "$(cat "$scratch"/thr.u{1,2,3} | tr '\n' ' ')" "12 9 3 "

# A unit that runs alone waits for the others, takes the whole share and holds back the rest; two run one after another.
reset
MTG_TEST_THREADS=24 sched 'unset RUST_TEST_THREADS
  unit a1 tests "$(work a1 1); echo \$RUST_TEST_THREADS >'"$scratch"'/thr.a1"; u_alone[a1]=1
  unit a2 tests "$(work a2 1)"; u_alone[a2]=1
  for i in 1 2 3; do unit u$i tests "$(work u$i 3)"; done'
check "alone: all ok" "$rc" 0
check "alone: the others first, side by side" "$(head -n 3 "$scratch/events" | cut -d' ' -f2 | tr -d '\n')" sss
check "alone: one at a time after them" "$(tail -n 4 "$scratch/events" | tr '\n' ' ')" "a1 s a1 e a2 s a2 e "
check "alone: the whole share" "$(cat "$scratch/thr.a1")" 24

reset
sched 'for i in 1 2 3; do unit p$i pg "$(work p$i 1)"; done'
check "postgres units run one at a time" "$(peak)" 1
check "postgres units all run" "$(grep -c ' e$' "$scratch/events")" 3
reset
sched 'for i in 1 2; do unit "p::x#$i" pg "$(work x$i 2)"; done; unit "p::y#1" pg "$(work y1 1)"'
check "postgres shards of one binary share the lock" "$(peak) $(tail -n 2 "$scratch/events" | tr "\n" " ")" "2 y1 s y1 e "

# With a server each, the Postgres units run side by side past a held lock, each on its own URL, and stop their servers.
pg_start() { echo "srv$BASHPID postgres://fake/$BASHPID"; }
pg_stop() { echo "$1" >>"$scratch/stopped"; }
reset
: >"$scratch/stopped"
# The lock stays held until the units are done, and each unit records whether it started before the lock was let go: a
# run that waited for the lock would start later (the holder gives up after a minute), so no timing is involved.
hold_lock "$pg_lock"
pg_mode=own sched 'for i in 1 2 3; do
  unit p$i pg "if [ -e '"$scratch"'/gone ]; then echo waited; else echo early; fi >'"$scratch"'/lock.p$i; $(work p$i 3); echo \$DATABASE_URL >'"$scratch"'/url.p$i"
done'
release_lock
check "own servers: side by side" "$(peak)" 3
check "own servers: no lock wait" "$(cat "$scratch"/lock.p? | sort | uniq -c | tr -s ' ' | tr '\n' ' ')" " 3 early "
check "own servers: one URL each" "$(sort -u "$scratch"/url.p? | grep -c '^postgres://fake/')" 3
check "own servers: all stopped" "$(sort -u "$scratch/stopped" | wc -l)" 3
pg_start() { return 1; }
pg_mode=own sched 'unit p1 pg "touch '"$scratch"'/ran.p1"'
check "own servers: a server that does not start fails the unit" "$rc $(grep -c 'could not start a Postgres server' <<<"$out") $([[ -e "$scratch/ran.p1" ]] && echo ran || echo not)" "1 1 not"

# Another check holds the Postgres lock until the other unit is done: that one runs meanwhile and the Postgres unit
# follows once the lock is free.
reset
hold_lock "$pg_lock"
sched "unit p1 pg \"\$(work p1 1); if [ -e $scratch/release ]; then echo after; else echo early; fi >$scratch/after.p1\"
       unit t1 tests \"\$(work t1 1); touch $scratch/release\""
release_lock
check "postgres lock: others first" "$(tr '\n' ' ' <"$scratch/events")" "t1 s t1 e p1 s p1 e "
check "postgres lock: waited" "$(cat "$scratch/after.p1")" after

# A check that only waits for the Postgres lock does not count as running, and counts again after.
take_lease
check "lease: own check counts" "$(running_checks)" 1
exec 8>"$lease_dir/run.other"; flock -n 8
check "lease: two checks" "$(running_checks)" 2
drop_lease
check "lease: waiting check not counted" "$(running_checks)" 1
take_lease
check "lease: counted again after" "$(running_checks)" 2
exec 8>&-

# The Postgres unit sizes its threads from the share after the wait: with no other check it gets what is free (at most 12).
hold_lock "$pg_lock"
{ sleep 0.5 && touch "$scratch/release"; } &
MTG_TEST_THREADS=24 sched 'unset RUST_TEST_THREADS; unit p1 pg "echo \$RUST_TEST_THREADS >'"$scratch"'/thr.p1"'
release_lock
check "postgres lock: threads after the wait" "$(cat "$scratch/thr.p1")" 12

# A failure leaves the others to run: the run ends red with every failed test of every unit, a shard's under its binary.
sched 'unit bad1 tests "echo \"test m::one ... FAILED\"; echo failures:; echo boom; echo test result: FAILED; exit 101"
       unit late tests "sleep 0.5; echo ran >'"$scratch"'/late"
       unit "c::x#1" tests "echo \"test m::two ... FAILED\"; echo test result: FAILED; exit 101"
       unit "c::x#2" tests "sleep 0.3; echo \"test m::three ... FAILED\"; echo test result: FAILED; exit 101"
       shard_left[c::x]=2 shard_total[c::x]=2'
check "goes on: exit code" "$rc" 1
check "goes on: the others run" "$(cat "$scratch/late") $(grep -c '^\[tests\] late ok' <<<"$out")" "ran 1"
check "goes on: every failed test last" "$(sed -n '/^failed tests:/,$p' <<<"$out" | sort | tr '\n' '|')" \
  "  bad1: m::one|  c::x: m::three|  c::x: m::two|failed tests:|"
check "goes on: the binary of a failed shard" "$(grep -c '^\[tests\] c::x FAILED (.*, 2 shards)$' <<<"$out")" 1
sched 'on_unit_ok() { echo "stamped $1"; }; on_unit_end() { echo "ended $1"; }
       unit good tests true; unit bad tests false'
check "goes on: only what passed is stamped" "$(grep '^stamped\|^ended' <<<"$out" | sort | tr '\n' '|')" "ended bad|ended good|stamped good|"

# As `check.sh` does, `on_unit_end` keeps the seconds of a phase in the caller's own table, whatever the name of the unit.
table='on_unit_end() { secs[$1]="${unit_secs[$1]}"; }; report() { echo "table: ${!secs[*]} ${secs["script tests"]}"; }'
sched "$table"'; unit "script tests" phase true; run_units; report'
check "table of the caller: a name with a space, ok" "$rc $(grep -c '^table: .*script tests.* [0-9]*$' <<<"$out")" "0 1"
sched "$table"'; unit "script tests" phase false; unit late tests true; run_units || true; report'
check "table of the caller: a name with a space, red" "$rc $(grep -c '^table: .*script tests.* [0-9]*$' <<<"$out")" "1 1"
check "table of the caller: the run goes on" "$(grep -c '^\[tests\] late ok' <<<"$out")" 1

# A unit starts only while the memory of the running ones leaves room for it; one that needs more than all runs alone.
memory_case() { # <MiB of the computer> <MiB of each unit>
  reset
  MTG_TEST_MEMORY="$1" sched 'for i in 1 2 3 4; do unit u$i tests "$(work u$i '"$3"')"; u_mem[u$i]='"$2"'; done'
  check "memory: $2 MiB each in $1: all run" "$rc $(grep -c ' e$' "$scratch/events")" "0 4"
}
memory_case 10000 2500 3
check "memory: four fifths hold three" "$(peak)" 3
memory_case 1000 5000 1
check "memory: too much for the computer runs one at a time" "$(peak)" 1
memory_case 100000 2500 4
check "memory: plenty leaves the threads to decide" "$(peak)" 4
check "memory: split among the checks" "$(memory_share 10000 1) $(memory_share 10000 2) $(memory_share 10000 0)" "8000 4000 8000"
unit_mem_file="$scratch/unit-mem"
sched 'unit "c::y#1" tests "sleep 5"; unit "c::y#2" tests true; shard_left[c::y]=2'
check "memory: each binary is remembered once" "$(grep -c '^c::y [0-9]*$' "$unit_mem_file")" 1

# With stop_early the first failure stops the rest, and the failing names come last.
# A run that waited for the long unit would take its 120 s: the bound is far from any machine's slowness.
sched 'stop_early=1; unit long tests "echo \$\$ >'"$scratch"'/long.pid; exec sleep 120"
       unit bad tests "sleep 0.4; echo \"test m::broken ... FAILED\"; echo failures:; echo boom; exit 101"'
check "fail-fast: exit code" "$rc" 1
check "fail-fast: quick" "$((elapsed < 60 ? 1 : 0))" 1
check "fail-fast: the others are gone" "$(ps -o stat= -p "$(<"$scratch/long.pid")" | grep -qv '^Z' && echo alive || echo gone)" gone
check "fail-fast: failing names last" "$(tail -n 2 <<<"$out" | tr '\n' '|')" "failed tests:|  bad: m::broken|"

# With stop_early a unit that failed while the caller compiled stops the run at the next look.
sched 'stop_early=1; unit bad tests "exit 3"; start_ready
       until [[ -s "${u_log[bad]}.rc" ]]; do sleep 0.05; done
       reap_done; unit never tests "touch '"$scratch"'/never"'
check "early failure: exit code" "$rc $([[ -e "$scratch/never" ]] && echo ran || echo stopped)" "1 stopped"

# A unit the shell already reported done is not one `wait -n` returns (a busy machine meets this while the scheduler
# waits; `jobs` reports it here at once): the run still takes it in, with its exit code.
sched 'unit gone tests "exit 0"; start_ready
       for p in "${!running[@]}"; do n=0; while kill -0 "$p" 2>/dev/null && ((n++ < 1200)); do sleep 0.05; done; done
       jobs >/dev/null; finish_one'
check "reported unit: taken in" "$rc $(grep -c '^\[tests\] gone ok' <<<"$out")" "0 1"

# The web checks run the typecheck, lint, format and tests in order, or only the vitest files a diff touches.
mkdir -p "$scratch/fake"
printf '#!/bin/sh\necho "pnpm $*" >>%s/pnpm.log\n' "$scratch" >"$scratch/fake/pnpm"
chmod +x "$scratch/fake/pnpm"
PATH="$scratch/fake:$PATH" sched 'add_web_unit "'"$scratch"'" full base1'
check "web full" "$(tr '\n' '|' <"$scratch/pnpm.log")" "pnpm --silent typecheck|pnpm --silent lint|pnpm --silent format|pnpm --silent test|"
: >"$scratch/pnpm.log"
PATH="$scratch/fake:$PATH" sched 'add_web_unit "'"$scratch"'" changed base1'
check "web changed" "$(tail -n 1 "$scratch/pnpm.log")" "pnpm exec vitest run --changed base1 --passWithNoTests"

# A unit over the run cap is killed and named as hung.
sched 'test_timeout=0.02; unit stuck tests "echo test m::stuck has been running for over 60 seconds; sleep 30"'
check "cap: exit code" "$rc" 1
check "cap: names the hung test" "$(grep -c 'exceeded .* a hung test' <<<"$out")" 1

# Shards: a binary whose recorded tests weigh enough runs as processes of about the target seconds, the longest test
# first; a shard of one seeded campaign plays its seeds on its threads, and the binary reports once.
hist="$scratch/test-secs"
printf 'u::x\tm::a\t200\nu::x\tm::b\t100\nu::x\tm::c\t60\nu::x\tm::d\t40\nu::y\tm::a\t9\n' >"$hist"
check "shards: plan" "$(printf 'm::d\nm::c\nm::b\nm::a\nm::new\n' | shard_plan u::x "$hist" 240 | tr '\t\n' ' |')" \
  "1 200.0 m::a|2 200.0 m::b|2 200.0 m::c|2 200.0 m::d|1 200.0 m::new|"
check "shards: one shard under the target" "$(printf 'm::a\nm::b\n' | shard_plan u::y "$hist" 240 | cut -f1 | sort -u)" 1
check "shards: weight" "$(history_total u::x "$hist") $(history_total u::none "$hist")" "400 0"
fake="$scratch/fake-test"
cat >"$fake" <<EOF
#!/bin/sh
if [ "\$1" = --list ]; then printf 'm::a: test\nm::b: test\nm::c: test\nm::d: test\n'; exit 0; fi
shift 4
for n in "\$@"; do echo "test \$n ... ok <1.5s>"; echo "\$n \$RUST_TEST_THREADS \${MTG_SEED_WORKERS:--}" >>$scratch/runs; done
EOF
chmod +x "$fake"
: >"$scratch/runs"
MTG_TEST_THREADS=24 sched 'unset RUST_TEST_THREADS; test_secs_file='"$hist"' seed_units=u::
  unit_crate[u::x]=c unit_rerun[u::x]="cargo test -p c --test x --"
  shard_words '"$fake"' u::x && add_shards u::x tests '"$scratch"' "" '"$fake"'; order_queue
  echo "queue: ${queue[*]}"; run_units; record_test_history'
check "shards: all ok" "$rc" 0
check "shards: heaviest first" "$(grep '^queue:' <<<"$out")" "queue: u::x#1 u::x#2"
check "shards: every test once" "$(cut -d' ' -f1 "$scratch/runs" | sort | tr '\n' ' ')" "m::a m::b m::c m::d "
check "shards: the campaign plays its seeds on the threads" "$(grep '^m::a ' "$scratch/runs")" "m::a 1 3"
check "shards: the others run as tests" "$(grep -c ' -$' "$scratch/runs")" 3
check "shards: one line for the binary" "$(grep -c '^\[tests\] u::x' <<<"$out") $(grep -c '^\[tests\] u::x ok (.*, 2 shards)$' <<<"$out")" "1 1"
check "shards: history follows the run" "$(grep -c $'^u::x\tm::[abcd]\t1.5$' "$hist") $(grep -c '^u::y' "$hist")" "4 1"
printf 'u::x\tm::a\t50\n' >"$hist"
check "shards: a light binary stays whole" "$(test_secs_file="$hist"; shard_words "$fake" u::x && echo sharded || echo whole)" whole
check "shards: seed threads" "$(seed_threads 24 200) $(seed_threads 24 5000) $(seed_threads 4 5000) $(seed_threads 1 10)" "3 8 4 2"
echo "test m::a ... ok <0.1s>" >"$scratch/fast.log"
record_test_secs "$hist" "u::x=$scratch/fast.log"
check "shards: a test that got fast leaves the history" "$(wc -l <"$hist")" 0
# A walk that keeps its verdicts on cards weighs what judging them takes, whatever this run found kept.
export MTG_VERDICTS_DIR="$scratch/verdicts"
mkdir -p "$MTG_VERDICTS_DIR"
printf 'm::part_1\t90\nm::part_1\t80\nm::part_2\t3\n' >"$MTG_VERDICTS_DIR/judging-secs"
printf 'test m::part_%s ... ok <%ss>\n' 1 0.2 2 5 3 0.2 >"$scratch/kept.log"
record_test_secs "$hist" "u::x=$scratch/kept.log"
check "shards: kept verdicts leave a walk its judging seconds" "$(sort "$hist" | tr '\t\n' '  ')" "u::x m::part_1 80 u::x m::part_2 5 "

finish check_sched
