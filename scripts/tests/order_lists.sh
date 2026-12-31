#!/usr/bin/env bash
# Goal: the lists rebuilt from research/order.tsv lose no line: what the table does not know, or judged by another
# text, stands under "Not placed yet"; only a line with a reason goes, and it is named.
set -euo pipefail
cd "$(dirname "$0")/../.."
exec node scripts/tests/order_lists.mjs
