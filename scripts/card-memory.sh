#!/usr/bin/env bash
# Measures the peak resident memory of the card jobs on the full card set (docs/performance.md, Card memory): the
# post-release `compile --all` (every row written, as after a compiler change) and `coverage --all --snapshot`, and with
# --refresh the daily `refresh --force` (it fetches what changed upstream into the cache and compiles every row again),
# each in a scratch database filled from the cache; fails when one peaks over the limit.
#
#   scripts/card-memory.sh [--refresh] [--keep] [--bin PATH]
#
# --keep leaves the scratch database; --bin measures a built mtg-cli instead of building the release one.
# Environment: MTG_MEMORY_LIMIT_MIB (1024), MTG_MEMORY_DB (magic_card_memory), MTG_CACHE_DIR (the cache `ingest` reads),
# MTG_GNU_TIME (GNU time; else /usr/bin/time, else `nix shell nixpkgs#time`). The databases live in the Postgres container
# on port 5432 (`docker compose up -d db` in the main checkout).
set -euo pipefail
cd "$(dirname "$0")/.."

limit=${MTG_MEMORY_LIMIT_MIB:-1024}
db=${MTG_MEMORY_DB:-magic_card_memory}
refresh=false keep=false bin=
while (($#)); do
  case "$1" in
    --refresh) refresh=true ;;
    --keep) keep=true ;;
    --bin) bin=$2 && shift ;;
    *) echo "usage: scripts/card-memory.sh [--refresh] [--keep] [--bin PATH]" >&2 && exit 2 ;;
  esac
  shift
done
if [[ -z $bin ]]; then
  cargo build --release --locked -q -p mtg-cli
  bin="${CARGO_TARGET_DIR:-target}/release/mtg-cli"
fi

container=$(docker ps --format '{{.Names}} {{.Ports}}' | awk '/:5432->5432\/tcp/ { print $1; exit }')
if [[ -z $container ]]; then
  echo "card-memory: no Postgres container on port 5432; start one with docker compose up -d db" >&2
  exit 1
fi
psql() { docker exec -i -e PGOPTIONS="-c client_min_messages=warning" "$container" psql -U magic -d "$1" -v ON_ERROR_STOP=1 -Atqc "$2"; }
gnu_time() {
  if [[ -n ${MTG_GNU_TIME:-} ]]; then
    "$MTG_GNU_TIME" "$@"
  elif [[ -x /usr/bin/time ]]; then
    /usr/bin/time "$@"
  else
    nix shell nixpkgs#time -c time "$@"
  fi
}
log=$(mktemp -d)
cleanup() {
  rm -rf "$log"
  $keep || psql postgres "DROP DATABASE IF EXISTS $db WITH (FORCE)" || true
}
trap cleanup EXIT

psql postgres "DROP DATABASE IF EXISTS $db WITH (FORCE)"
psql postgres "CREATE DATABASE $db"
export DATABASE_URL="postgres://magic:magic@localhost:5432/$db"
if ! "$bin" ingest >"$log/ingest" 2>&1; then
  echo "card-memory: ingest failed" >&2
  tail -5 "$log/ingest" >&2
  exit 1
fi

failed=0
# peak <name> <args...>: runs mtg-cli under GNU time and prints its peak resident memory in MiB.
peak() {
  local name=$1 mb
  shift
  if ! gnu_time -v "$bin" "$@" >"$log/out" 2>"$log/err"; then
    echo "card-memory: $name failed" >&2
    tail -5 "$log/err" >&2
    exit 1
  fi
  mb=$(awk -F': ' '/Maximum resident set size/ { print int($2 / 1024) }' "$log/err")
  printf '%-26s %6s MiB (limit %s MiB)\n' "$name" "$mb" "$limit"
  ((mb <= limit)) || failed=1
}

peak "compile --all" compile --all
peak "coverage --all --snapshot" coverage --all --snapshot
if $refresh; then
  psql "$db" "UPDATE card_rules SET compiler_version = 'stale'"
  peak "refresh --force" refresh --force --even-if-games
fi
exit "$failed"
