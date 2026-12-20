#!/usr/bin/env bash
# Goal: `scripts/judge-diff.sh` builds the checker at the base with the working tree's example and in a target directory
# of its own, passes the slice to both judges, passes when their dumps agree, fails and shows the difference when they
# do not, leaves no worktree or work directory behind, and answers an unknown argument with its usage. Every case runs
# in a temporary git repository with a stubbed cargo whose checker dumps the verdict file of the checkout it was built
# in, so no real build is needed.
set -euo pipefail
script=$(cd "$(dirname "$0")/.." && pwd)/judge-diff.sh

scratch=$(mktemp -d "${TMPDIR:-/tmp}/judge-diff-test.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
export TMPDIR="$scratch" CARGO_TARGET_DIR="$scratch/target" RUNS="$scratch/runs" BUILDS="$scratch/builds"
# A commit hook runs this with GIT_DIR and GIT_INDEX_FILE set; the scratch repository must not see any of them.
for var in $(compgen -e | grep '^GIT_' || true); do unset "$var"; done
export GIT_AUTHOR_NAME=probe GIT_AUTHOR_EMAIL=probe@localhost GIT_COMMITTER_NAME=probe GIT_COMMITTER_EMAIL=probe@localhost
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/dev/null
failures=0 cases=0

# check <name> <got> <want>: count a case and report a difference.
check() {
  cases=$((cases + 1))
  if [[ "$2" != "$3" ]]; then
    failures=$((failures + 1))
    echo "FAIL $1: got [$2], want [$3]"
  fi
}

# The stub cargo logs the target directory of each build and builds a checker that dumps the checkout's verdicts and its
# example and logs the arguments it ran with.
mkdir -p "$scratch/bin"
cat >"$scratch/bin/cargo" <<'EOF'
#!/usr/bin/env bash
echo "$CARGO_TARGET_DIR" >>"$BUILDS"
bin="$CARGO_TARGET_DIR/profiling/examples/checker_cost"
mkdir -p "$(dirname "$bin")"
cat >"$bin" <<STUB
#!/usr/bin/env bash
echo "\$*" >>"$RUNS"
while ((\$#)); do [[ \$1 == --dump ]] && dump=\$2; shift; done
{ cat "$PWD/verdicts.txt"; sed "s/^/  /" "$PWD/crates/mtg-cli/examples/checker_cost.rs"; } >"\$dump"
echo "1 Commander-legal cards, judging 0.1 s (1 cards judged)"
STUB
chmod +x "$bin"
EOF
chmod +x "$scratch/bin/cargo"
export PATH="$scratch/bin:$PATH"

repo=$scratch/repo
mkdir -p "$repo/scripts" "$repo/crates/mtg-cli/examples"
cp "$script" "$repo/scripts/"
git -C "$repo" init -q
echo "Card | Verified" >"$repo/verdicts.txt"
echo "old example" >"$repo/crates/mtg-cli/examples/checker_cost.rs"
git -C "$repo" add -A && git -C "$repo" commit -qm one
first=$(git -C "$repo" rev-parse HEAD)
echo "Card | Manual" >"$repo/verdicts.txt"
echo "new example" >"$repo/crates/mtg-cli/examples/checker_cost.rs"
git -C "$repo" commit -qam two
second=$(git -C "$repo" rev-parse HEAD)

# run <args...>: the script in the repository; $out holds its output, $err its errors, $rc its status.
run() {
  rc=0
  rm -f "$RUNS" "$BUILDS"
  out=$("$repo/scripts/judge-diff.sh" "$@" 2>"$scratch/err") || rc=$?
  err=$(cat "$scratch/err")
}

run "$second"
check "the same verdicts pass" "$rc" 0
check "it says so with the cards and lines" "$(tail -1 <<<"$out")" "judge-diff: the same verdicts on all 1 cards (2 lines)"
check "both judges ran on every card" "$(sort -u "$RUNS" | sed 's#--dump .*/#--dump #')" \
  "--only judge --every 1 --dump after.txt
--only judge --every 1 --dump before.txt"
check "the base builds in a target directory of its own" "$(cat "$BUILDS")" \
  "$CARGO_TARGET_DIR/judge-base
$CARGO_TARGET_DIR"

run "$first" --every 7
check "other verdicts fail" "$rc" 1
check "the difference is shown, the base's example being the working tree's" "$(grep '^[<>]' <<<"$err")" \
  "< Card | Verified
> Card | Manual"
check "the slice reaches both judges" "$(grep -c -- '--every 7 ' "$RUNS")" 2
check "no worktree is left" "$(git -C "$repo" worktree list | wc -l)" 1
check "no work directory is left" "$(find "$scratch" -maxdepth 1 -name 'judge-diff.*' | wc -l)" 0

run "$second" --keep
kept=$(sed -n 's/^judge-diff: kept //p' <<<"$out")
check "--keep leaves the dumps" "$([[ -f $kept/before.txt && -f $kept/after.txt ]] && echo 0 || echo 1)" 0

run --nonsense
check "unknown argument" "$rc" 2

if ((failures)); then
  echo "judge-diff: $failures of $cases cases failed"
  exit 1
fi
echo "judge-diff: $cases cases ok"
