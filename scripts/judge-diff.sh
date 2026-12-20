#!/usr/bin/env bash
# Proves that a change leaves the checker's verdicts as they were (docs/performance.md, Judging): builds the `mtg-cli`
# example `checker_cost` at BASE and in the working tree (both with the working tree's example), judges every
# Commander-legal card of the newest Oracle Cards download with each and compares what they found, card by card: the
# rules source, support state and blockers, a digest of the deciding rules, and the read-back verdict and wording of each
# of their clauses. Fails on the first difference.
#
#   scripts/judge-diff.sh [BASE] [--every N] [--keep]
#
# BASE defaults to the merge base with origin/main; --every N judges one card in N (a quick slice); --keep leaves the
# binaries and dumps in the work directory it prints. Each judge runs on one core, its dump on up to eight.
set -euo pipefail
cd "$(dirname "$0")/.."

base= every=1 keep=false
while (($#)); do
  case "$1" in
    --every) every=$2 && shift ;;
    --keep) keep=true ;;
    -*) echo "usage: scripts/judge-diff.sh [BASE] [--every N] [--keep]" >&2 && exit 2 ;;
    *) base=$1 ;;
  esac
  shift
done
base=${base:-$(git merge-base HEAD origin/main)}
target=${CARGO_TARGET_DIR:-$PWD/target}
work=$(mktemp -d "${TMPDIR:-/tmp}/judge-diff.XXXXXX")
cleanup() {
  git worktree remove --force "$work/base" 2>/dev/null || true
  if $keep; then echo "judge-diff: kept $work"; else rm -rf "$work"; fi
}
trap cleanup EXIT

# build <checkout> <target dir> <binary>: the profiling build of the example in a checkout, copied out. The base builds
# in a target directory of its own: cargo knows a workspace crate by its path in the workspace and the times of its
# sources, so in a shared one the second checkout would take the first one's crates for built already.
build() {
  (cd "$1" && CARGO_TARGET_DIR="$2" cargo build -q --profile profiling -p mtg-cli --example checker_cost)
  cp "$2/profiling/examples/checker_cost" "$3"
}

git worktree add -q --detach "$work/base" "$base"
cp crates/mtg-cli/examples/checker_cost.rs "$work/base/crates/mtg-cli/examples/checker_cost.rs"
build "$work/base" "$target/judge-base" "$work/before"
build . "$target" "$work/after"
"$work/before" --only judge --every "$every" --dump "$work/before.txt" >"$work/before.out" &
before=$!
"$work/after" --only judge --every "$every" --dump "$work/after.txt" >"$work/after.out"
wait "$before"
echo "before ($base): $(head -1 "$work/before.out")"
echo "after (working tree): $(head -1 "$work/after.out")"
cards=$(grep -vc '^ ' "$work/after.txt")
if cmp -s "$work/before.txt" "$work/after.txt"; then
  echo "judge-diff: the same verdicts on all $cards cards ($(wc -l <"$work/after.txt") lines)"
else
  echo "judge-diff: the verdicts differ (< $base, > working tree):" >&2
  diff "$work/before.txt" "$work/after.txt" | head -40 >&2
  exit 1
fi
