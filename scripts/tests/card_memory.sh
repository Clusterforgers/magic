#!/usr/bin/env bash
# Goal: the card memory script prints the peak of each card job, fails when one peaks over the limit, measures the
# refresh only when asked, drops its scratch database unless kept, and answers an unknown argument with its usage.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=probe.bash
source scripts/tests/probe.bash

# A docker with a throwaway Postgres beside the one on port 5432 that logs the container and statement of each psql, an
# mtg-cli that does nothing and a GNU time that reports the peak written in $scratch/peak.<first argument> (in kB) for
# the command it runs.
mkdir -p "$scratch/bin"
cat >"$scratch/bin/docker" <<'EOF'
#!/usr/bin/env bash
case "$1" in
  ps) printf 'probe-pg 127.0.0.1:49153->5432/tcp\nprobe-db 0.0.0.0:5432->5432/tcp\n' ;;
  exec)
    shift
    while [[ $1 == -* ]]; do
      [[ $1 == -e ]] && shift
      shift
    done
    echo "$1 ${*: -1}" >>"$SCRATCH/psql.log"
    ;;
esac
EOF
cat >"$scratch/bin/mtg-cli" <<'EOF'
#!/usr/bin/env bash
exit 0
EOF
cat >"$scratch/bin/time" <<'EOF'
#!/usr/bin/env bash
shift
"$@"
echo "	Maximum resident set size (kbytes): $(cat "$SCRATCH/peak.$2" 2>/dev/null || echo 1024)" >&2
EOF
chmod +x "$scratch/bin/"*
export SCRATCH="$scratch" PATH="$scratch/bin:$PATH" MTG_GNU_TIME="$scratch/bin/time" MTG_MEMORY_DB=magic_probe

run() {
  rm -f "$scratch/psql.log"
  rc=0
  out=$(scripts/card-memory.sh --bin "$scratch/bin/mtg-cli" "$@" 2>/dev/null) || rc=$?
}

# --- Peaks under and over the limit ---------------------------------------------------------------------------------

echo 524288 >"$scratch/peak.compile"
echo 307200 >"$scratch/peak.coverage"
run
check "both jobs under the limit pass" "$rc" 0
check "each job's peak in MiB" "$(awk '{ print $(NF-4) }' <<<"$out" | tr '\n' ' ')" "512 300 "
check "no refresh unless asked" "$(grep -c refresh <<<"$out" || true)" 0
check "the scratch database is made, then dropped, on port 5432" "$(cut -c1-24 "$scratch/psql.log" | tr '\n' '|')" \
  "probe-db DROP DATABASE I|probe-db CREATE DATABASE|probe-db DROP DATABASE I|"

echo 1153434 >"$scratch/peak.compile"
run
check "a job over the limit fails" "$rc" 1

echo 2097152 >"$scratch/peak.refresh"
export MTG_MEMORY_LIMIT_MIB=4096
run --refresh --keep
unset MTG_MEMORY_LIMIT_MIB
check "the refresh is measured on asking, after its rows are made stale" \
  "$rc $(grep -c 'refresh --force' <<<"$out") $(grep -c "compiler_version = 'stale'" "$scratch/psql.log")" "0 1 1"
check "a kept database is not dropped" "$(grep -c 'DROP' "$scratch/psql.log")" 1

# --- Usage ----------------------------------------------------------------------------------------------------------

rc=0
scripts/card-memory.sh --nonsense >/dev/null 2>&1 || rc=$?
check "unknown argument" "$rc" 2

finish card-memory
