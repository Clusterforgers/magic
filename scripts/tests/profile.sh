#!/usr/bin/env bash
# Goal: the profile script counts the calls a callgrind file records per function, ranks the binaries and tests of the
# check records by their last seconds with the slow list marked, and answers an unknown command with its usage.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=probe.bash
source scripts/tests/probe.bash

# --- Calls of a callgrind file -------------------------------------------------------------------------------------

cat >"$scratch/callgrind.out" <<'EOF'
fn=(1) main
cfn=(2) <mtg_engine::state::GameState as core::clone::Clone>::clone
calls=3 0
0 10
cfn=(3) mtg_engine::priority::priority_options
calls=1 0
0 5
fn=(4) mtg_engine::flow::next
cfn=(2)
calls=2 0
0 4
EOF
check "calls add up over callers" "$(scripts/profile.sh calls "$scratch/callgrind.out" 'clone$|priority_options$')" \
  "5 <mtg_engine::state::GameState as core::clone::Clone>::clone
1 mtg_engine::priority::priority_options"

# --- Check records -------------------------------------------------------------------------------------------------

records="$scratch/records"
mkdir -p "$records"
printf 'a::it 5\nb::it 9\na::it 30\n' >"$records/unit-secs.gate"
printf 'a::it 100\n' >"$records/unit-secs.full"
printf 'a::it\tread_sheet::every_card_of_the_corpus_has_a_sheet_and_a_verified_one_shows_every_ability\t12.5\nb::it\tquick::one\t0.7\n' \
  >"$records/test-secs"
out=$(MTG_CHECK_STAMPS="$records/stamps" scripts/profile.sh tests 1)
check "gate binary by its last seconds" "$(sed -n 2p <<<"$out")" "30 a::it"
check "full binary" "$(sed -n 4p <<<"$out")" "100 a::it"
check "slowest test marked as on the slow list" "$(sed -n 6p <<<"$out")" \
  "12.5 * a::it read_sheet::every_card_of_the_corpus_has_a_sheet_and_a_verified_one_shows_every_ability"
check "only as many tests as asked" "$(wc -l <<<"$out")" 6

# --- Usage ---------------------------------------------------------------------------------------------------------

rc=0
scripts/profile.sh nonsense >/dev/null || rc=$?
check "unknown command" "$rc" 2

finish profile
