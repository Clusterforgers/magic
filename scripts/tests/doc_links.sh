#!/usr/bin/env bash
# Goal: every pointer into docs/ leads somewhere: links, anchors, and headings named in words, in the notes and in code.
set -euo pipefail
cd "$(dirname "$0")/../.."
exec node scripts/tests/doc_links.mjs
