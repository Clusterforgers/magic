# Magic web platform

Browser-hosted Magic: The Gathering for friends. Rust backend + engine, React/TypeScript client, Postgres. Design: `docs/PLAN.md`. Work order: `docs/ROADMAP.md` (Order of work); card items: `docs/cards-backlog.md`; agent briefs: `docs/agents.md`. Design notes: `docs/engine.md`, `docs/cards-dsl.md`, `docs/protocol.md`, `docs/server.md`, `docs/web.md`, `docs/ui-design.md` (UX principles), `docs/ui-seat.md` (a player's pod), `docs/ui-measure.md` (is a new interface better), `docs/ui-abilities.md` (what the kinds of play ask), `docs/deck-check.md`, `docs/tutorial.md`, `docs/delves.md`, `docs/bots.md`, `docs/player-stats.md`, `docs/replays.md`, `docs/chat.md`, `docs/watching.md`, `docs/feedback.md`, `docs/data-sources.md`, `docs/deploy.md`, `docs/testing.md`, `docs/performance.md`.

## Layout
- `crates/mtg-core` shared value types · `mtg-engine` rules engine (no IO) · `mtg-cards` card DSL and compiler · `mtg-import` Scryfall/MTGJSON/deck parsing · `mtg-db` Postgres schema + repositories · `mtg-cli` card data, compile, coverage · `mtg-protocol` wire types · `mtg-server` axum + sqlx · `mtg-campaign` Delves · `mtg-stats` player statistics · `mtg-features` no code, one set of library features for every build · `mtg-testkit` scenarios/invariants/bots
- `web/` React + Vite + Tailwind + shadcn/ui + TanStack Router client; live game state in a zustand store keyed by object id

## Rules of the house
- The engine never does IO and never imports server, DB or network crates.
- Characteristics are derived from base values plus continuous effects (layers); never mutate them directly.
- Keywords and mechanics are implemented once in the engine; cards only reference them.
- No `unwrap`/`expect` outside tests; no `unsafe`; errors via `thiserror`.
- Docs: one short line on every public item. Inline comments only for a non-obvious why.
- Design notes and the roadmap: short and professional. Present tense and facts only: no history, dates, who asked, hand-off notes or uncertainty lists (open issues become roadmap items). Each file opens with one line of purpose. One line per roadmap item (the outcome); the design lives in `docs/*.md`.
- Tests: each test module opens with a `//! Goal:` line. Test mechanics across many cases (rstest tables, proptest), not single cards.
- Integration tests of a crate share one binary (`tests/it/main.rs`): add `tests/it/<name>.rs` and a `mod <name>;` line there, and import helpers with `use crate::common`. `mtg-testkit` has one binary per family instead (`tests/<family>/main.rs`, helpers in `tests/common`; `docs/testing.md`). Run a file's tests with `cargo test -p <crate> <name>::`.
- Every change ships with tests that justify it.

## Commands
- `scripts/check.sh [fast|rust|web|all|affected [BASE]|gate [BASE]|release [BASE]] [--force] [--stop] [--list]` runs fmt, clippy and tests (`docs/testing.md`); it goes on after a failure and names everything red at the end (`--stop` ends at the first). Agents run `gate`: the crates the diff against origin/main changes, without `scripts/slow-tests.txt`, one seed slice (`MTG_SEED_SLICE`). The orchestrator runs `affected` or `all` once per batch and `release` before a tag: the gate and the slow card tests in one schedule. Phases that passed on the same content are skipped (`--force` reruns); `--list` shows the selection. `scripts/setup.sh` enables the git hooks once.
- `scripts/verdicts.sh compare` judges every card again and fails on a kept verdict that differs from a fresh one (`docs/testing.md`, Kept verdicts).
- `scripts/release.sh [vX.Y.Z]` builds the two images, pushes them to the cluster registry, points the manifests at the tag and waits for the rollout; `--rollback vX.Y.Z` returns to an older tag (`docs/deploy.md`).
- Raw: `cargo fmt --all` · `cargo clippy --workspace --all-targets -- -D warnings` · `cargo test --workspace`
- `docker compose up -d db` starts local Postgres; DB tests use `sqlx::test`, and `sqlx::query!` is checked offline against committed `.sqlx/` (refresh steps in `.cargo/config.toml`).
- `cargo run -p mtg-cli -- fetch scryfall`, `fetch decks`, then `ingest` fill the local database with cards and precons; `status` shows what is loaded (`docs/data-sources.md`).
- Wire types: `MTG_UPDATE_BINDINGS=1 cargo test -p mtg-protocol bindings::` regenerates `web/src/protocol/generated/`; the drift test fails while they are stale.
- `node scripts/ui-shot.mjs <url> <out-prefix> [--widths 1400,390] [--wait <js>]` screenshots a rendered page with headless Firefox (no Chromium here); open the PNG with the Read tool.
- Web (in `web/`): `pnpm typecheck` · `pnpm lint` · `pnpm format` · `pnpm test` · `pnpm e2e`. On NixOS set `CHROMIUM_PATH` to a Nix-built chromium binary for e2e.

## Workflow
- Keep context small: short tool output (`-q`, `tail`, `grep`), never re-read files already seen, delegate big work to agents with short briefs (`docs/agents.md`), suggest `/compact` between roadmap items.
- Delegate in pieces of about 15 minutes; agents commit after every finished module (`wip:` prefix for unfinished checkpoints).
- Build in roadmap order (`docs/ROADMAP.md`, Order of work): structure before additions, and a new event, decision or view field comes with its web support in the same piece.
- Finish a roadmap item in its own commit: delete its line, make a leftover a new lettered item and add a new area under Done. After a restart, run `git worktree list` and read each worktree's status before resuming work.
- Review agent output against these rules and run `scripts/check.sh` on the merged result before accepting it.

## Git
Never add Claude as co-author or any attribution line to commits or PR descriptions.
The `commit-msg` hook rejects attribution lines and runs `scripts/check.sh fast` unless the message starts with `wip:`.
