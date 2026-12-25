#!/usr/bin/env bash
# Goal: the tests of one crate build on the libraries the whole workspace builds, so a build of the card crate alone does
# not compile the card library again; a crate that asks for a feature of its own is named.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=probe.bash
source scripts/tests/probe.bash

# The crates that need no network library; those of the others differ and are small.
crates=(mtg-core mtg-cards mtg-engine mtg-import mtg-testkit mtg-protocol mtg-stats mtg-campaign)

# units <crate...>: sets rc and what the build of the crates alone compiles anew.
units() {
  rc=0
  out=$(node scripts/lib/build-units.mjs "$@" 2>"$scratch/err") || rc=$?
}

for crate in "${crates[@]}"; do
  units "$crate"
  check "$crate builds on the workspace's libraries" "$rc $out" "0 "
done

units mtg-db
check "a crate with features of its own is named with the library" "$rc $(grep -om1 "^mtg-db: .* tokio" <<<"$out" | wc -l)" "1 1"

finish check-features
