# Agent briefs

How work is handed out: the brief of a worktree agent, the brief of a cloud pack, and the rules of the orchestrator. The rules every agent follows are in `CLAUDE.md`; what comes next is in [ROADMAP.md](ROADMAP.md).

## Brief template

```
Task: <one roadmap item, about 15 minutes; at about 80 model turns commit and report what is left>
Start: `scripts/warm-target.sh use`, then prefix every cargo or check command with `PATH=$PWD/scripts/warm-bin:$PATH` (docs/testing.md, Warm worktrees).
Read first: CLAUDE.md, the item in docs/ROADMAP.md or docs/cards-backlog.md, <only the files you need>
Scope: only <crate or folder>; elsewhere only append-only workspace deps.
Deliver: <list>
Checks: `scripts/check.sh fast` before every non-wip commit; before the report `git merge main`, then `scripts/check.sh gate` once, in the background (no `pgrep -f` loop, no `sleep`). If main moved and the merge is clean, re-run only `fast`; never merge main again after a green gate.
Context: CARGO_BUILD_JOBS=4; read line ranges and each file once.
Commits: after every finished module or green run; `wip:` for checkpoints; no AI attribution.
Last step: `rm -rf target`.
Report (max 15 lines): files added, public API one line each, test counts, decisions, uncertainties.
```

## Cloud packs

A pack is about four hours of one cloud session on a branch of its own. Its brief adds to the template:

- Branch: `git fetch origin && git switch -c <pack> origin/<stage>`; commit after every finished step and push that branch alone. No pull request, no release, no cluster, no live database.
- Nobody is there to say yes: no question, no message to another session, no change of the environment, no `rm` with a variable or a wildcard in the path (`git rm` by full name, new names for scratch files), no detached shell, nothing read or written outside the repository and the scratch folder.
- The cloud has no card download: tests that read `MTG_CACHE_DIR` fail or skip there and are listed, not worked around. One card's Oracle text and rulings come from `api.scryfall.com` (at most 5 requests a second), and nothing about the project is sent anywhere.
- Every program runs under a memory limit (`ulimit -v 12000000`); one that hits it is a finding.
- The git hooks are off in a cloud clone: run `scripts/check.sh fast` by hand, and judge a run by its exit code and its `test result` lines.
- The last commit starts with `done:` and says in under 15 lines what works now, the check results, what could not run, how the branch merges with those beside it, and what is left.

A reader's verdict on a card, a game or a text never approves a card; only a player's reading does ([cards-dsl.md](cards-dsl.md), Read tier).

## Orchestrator rules

- Each agent works in its own git worktree. Merge after a green check of the merged result, once per batch: `scripts/check.sh all` when the batch touches `web/` or the protocol, `affected` otherwise; that run also stamps the crates for the release (`docs/testing.md`). Before a tag `scripts/check.sh release` runs the gate and the slow card tests in one schedule and ends with one list of what is red.
- Model tiers: cheap agents (Sonnet; Haiku for pattern work with goldens) write pieces; one Opus validator reviews each batch for rules correctness or against UI screenshots and fixes only what its report names. Opus writes design work: protocol and view shapes, engine rule changes, the payment model.
- A piece is at most about 80 model turns: every turn re-reads the context, and an idle gap over five minutes re-writes the cache.
- Run about eight agents at most (24 cores; more breaks clock-dependent web tests), and only agents that cannot affect each other: different modules, roadmap items, e2e ports and scratch databases. Structure items that reshape shared code run alone.
- Push `main` after every merge and before launching agents: worktree agents branch from `origin/main` and see claims (`[~]`) only once pushed.
- Merge an agent by fast-forward when `main` is an ancestor of its tip; otherwise send it back to merge `main`. Merge one agent at a time and check after each; ask agents still running to merge `main` before they report.
- Never `cd` into an agent worktree from the orchestrator shell; use `git -C <path>` and `--no-stat`.
- After a restart, read `git worktree list` and each worktree's `git status` before resuming.
- `scripts/agent-status.sh` shows CPU by worktree, test binaries running over 15 minutes (a hung game: the agent kills the run and finds the seed), orphaned processes, self-matching wait loops and scratch databases. Remove a stray `agent-*` compose project with `docker compose -p <name> down -v`.
- Warm worktrees: after a green, pushed batch with no agent compiling, `scripts/warm-target.sh refresh` (about 7 minutes, 12 GB per entry, newest two kept); `list` shows the entries.
- Disk: after merging, `git worktree remove` and `git branch -d`; each agent deletes its own `target/`.
- Dependencies: after a round, `cargo update --dry-run`; the (dep) piece updates alone, since `Cargo.lock` changes rebuild every worktree.
- Corpus fixtures (`crates/mtg-cards/tests/fixtures/corpus/*.json`) are trimmed Scryfall records from `~/.cache/mtg-cli/scryfall`; ids, set, number and date are real.
- Coverage is measured in a scratch database (`ingest`, `compile`, `coverage` with `--database-url`), never in `magic`.
- A piece that adds or rewrites drafts runs `cargo test -p mtg-testkit --test plays`: a reworded rule that reads the same can play differently.
- Never chain checks through pipes without `set -o pipefail`. Validate parsers and importers against real data.
- A check failing with `E0514` crossed a toolchain update: run it again; after an update run `docker compose up -d db` and `scripts/agent-status.sh`.
- Edit roadmap lines by their id, never by a line number in a shell variable. When a round ends, set the next one in `research/order.tsv` and rebuild both lists with `node scripts/order-lists.mjs`: it drops only lines with a reason and keeps what the table does not know under "Not placed yet".

## Merge conflicts

- Counts kept in code are recounted after merging branches that each added one: `TEMPLATES: [Template; N]` (`compile/read/effects.rs`), the list `PLAYED` in `resolve/prim/mod.rs`, the keyword name lists.
- A conflict in a list (keyword names, test modules, `reproduced.txt`) keeps both sides; `reproduced.txt` is re-sorted with `LC_ALL=C sort -u`, then `cargo fmt`. The check runs again after any conflict.
- A new enum variant as large as the largest one can break a size test (`Event` is at most 144 bytes): box the payload.
- A wire-type change regenerates the bindings and can break the web: `gate` and `affected` then run the whole web check.
- Parallel agents: land a foundation first, with seams so each later agent edits only its own file and docs bullet; give each a distinct dev-server port.
