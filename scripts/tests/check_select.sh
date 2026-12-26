#!/usr/bin/env bash
# Goal: `scripts/check.sh affected --list` picks the phases a diff can break, and a content stamp skips a crate.
# Each case commits a probe change on top of HEAD into a throwaway object store and lists the diff of the two commits.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=probe.bash
source scripts/tests/probe.bash

# expect <name> <listing> <without Postgres> <with Postgres> <web>
expect() {
  check "$1" "$(field "$2" "tests without Postgres")|$(field "$2" "tests with Postgres")|$(field "$2" "web")" "$3|$4|$5"
}

# case_diff <name> <without Postgres> <with Postgres> <web> -- <changed path...>
case_diff() {
  local name="$1" other="$2" pg="$3" web="$4" commit
  shift 5
  commit=$(probe_commit "$@")
  expect "$name" "$(scripts/check.sh affected --list "$head" "$commit")" "$other" "$pg" "$web"
}

all_other="mtg-campaign mtg-cards mtg-core mtg-engine mtg-features mtg-import mtg-protocol mtg-stats mtg-testkit"
all_pg="mtg-cli mtg-db mtg-server"
case_diff "only docs" - - none -- docs/ROADMAP.md CLAUDE.md
case_diff "other scripts" - - none -- scripts/agent-status.sh
case_diff "mtg-cards" "mtg-campaign mtg-cards mtg-engine mtg-protocol mtg-stats mtg-testkit" "mtg-cli mtg-server" none -- crates/mtg-cards/src/lib.rs
case_diff "mtg-core" "${all_other/ mtg-features/}" "$all_pg" none -- crates/mtg-core/src/lib.rs
case_diff "only web" - - changed -- web/src/lib/flash.ts
case_diff "web config" - - full -- web/src/lib/flash.ts web/package.json
case_diff "bindings" mtg-protocol - full -- web/src/protocol/generated/Rule.ts
case_diff "protocol fixture" mtg-protocol - changed -- web/src/protocol/fixtures/probe.json
case_diff "mtg-protocol" "mtg-protocol mtg-stats" "mtg-server" full -- crates/mtg-protocol/src/lib.rs
case_diff "Cargo.lock" "$all_other" "$all_pg" full -- Cargo.lock
case_diff "check.sh" "$all_other" "$all_pg" full -- scripts/check.sh
case_diff "check lib" "$all_other" "$all_pg" full -- scripts/lib/check-plan.sh
case_diff "slow list" - - none -- scripts/slow-tests.txt
case_diff "seed slices" - - none -- scripts/seed-slices.txt
case_diff "mtg-db" - "$all_pg" none -- crates/mtg-db/src/lib.rs
case_diff "migration" - "$all_pg" none -- crates/mtg-db/migrations/9999_probe.sql
case_diff ".sqlx" - "$all_pg" none -- .sqlx/query-probe.json
case_diff "web and mtg-cli" - "mtg-cli" changed -- web/src/lib/flash.ts crates/mtg-cli/src/main.rs

# A stamp for the content of the working tree skips those crates: the diff runs from a probe base back to the tree.
# A diff against the working tree also lists its untracked files, so these cases leave them out (every one is ignored):
# what is tracked, changed or not, is in the probe base already, and the cases do not depend on the tree they run in.
printf '*\n' >"$scratch/ignore-untracked"
n=${GIT_CONFIG_COUNT:-0}
export GIT_CONFIG_COUNT=$((n + 1)) "GIT_CONFIG_KEY_$n=core.excludesFile" "GIT_CONFIG_VALUE_$n=$scratch/ignore-untracked"
# shellcheck source=../lib/check-plan.sh
source scripts/lib/check-plan.sh
load_graph
snap=$(snapshot_tree)
probe_tree="$snap"
: >"$MTG_CHECK_STAMPS"
for crate in mtg-db mtg-server; do
  stamp_line "$snap" test "$crate"
  echo "$REPLY" >>"$MTG_CHECK_STAMPS"
done
expect "stamped" "$(scripts/check.sh affected --list "$(probe_commit crates/mtg-db/src/lib.rs)")" - mtg-cli none
expect "forced" "$(scripts/check.sh affected --list --force "$(probe_commit crates/mtg-db/src/lib.rs)")" - "$all_pg" none

finish check_select
