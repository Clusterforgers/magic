#!/usr/bin/env bash
# Goal: the bots' table of known combos holds the combos whose cards play, sorted by what they do to a game.
set -euo pipefail
cd "$(dirname "$0")/../.."
exec node scripts/tests/combos.mjs
