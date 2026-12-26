#!/usr/bin/env bash
# The kept verdicts on cards (docs/testing.md, Kept verdicts): judges the cards of every walk that keeps them.
#
# scripts/verdicts.sh compare   every card again, against what is kept: fails on a verdict that differs
# scripts/verdicts.sh fresh     every card again, whatever is kept, keeping nothing
# scripts/verdicts.sh keep      the cards whose verdicts are not kept
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

case "${1:-}" in
  compare | fresh | keep) export MTG_VERDICTS="$1" ;;
  *) echo "usage: scripts/verdicts.sh compare|fresh|keep" >&2 && exit 2 ;;
esac

red=0
# A build that fails ends the run: there is nothing to judge with.
cargo build -p mtg-cards -p mtg-cli --tests --quiet || exit 1
cargo test --quiet -p mtg-cards --test it -- fix21::no_verified proposal_merge::the_merge \
  compile_corpus::the_renderer read_tier::approved_drafts || red=1
cargo test --quiet -p mtg-cli --test it -- drafts::the_checker automatic::no_commander || red=1
((red == 0)) && echo "verdicts ($1): as judged now" || echo "verdicts ($1): FAILED"
exit "$red"
