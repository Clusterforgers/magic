# Testing

How the checks run, what they select, and how a new worktree starts from a warm build.

## Commands

| Command | Who | Runs |
| --- | --- | --- |
| `scripts/check.sh fast` | commit hook | fmt, `prettier --list-different` over the staged `web/` files (without `web/node_modules` it warns and passes), clippy, the script tests |
| `scripts/check.sh gate [BASE]` | agents; the release gate | fmt, clippy of the changed crates, `cargo check` of their dependents, the script tests, the changed crates' tests without the slow list and with one seed slice, the web checks when `web/` changed |
| `scripts/check.sh affected [BASE]` | orchestrator, on `main` after a release | fmt, clippy, the script tests, every test of the changed crates and their dependents (slow list and every seed slice), the web checks the diff needs |
| `scripts/check.sh rust` | anyone | `fast` plus every cargo test |
| `scripts/check.sh web` | anyone | the web checks only |
| `scripts/check.sh all` | orchestrator, before a tag | everything |

- The gate aims at 10 to 15 minutes for an engine and web change on an idle 8-core machine. What it leaves out runs in `affected` on `main` after the release, so coverage only lands later. `check.sh` never runs Playwright; the release gate runs the key specs beside it.
- The diff is taken against the merge-base with `origin/main` (`BASE` names another; `gate BASE HEAD` compares two commits). `--list` prints the selection and exits; `--force` reruns phases that passed. A change to the check scripts alone selects no crate in the gate and every crate in `affected`; a change to `web/src/protocol` selects `mtg-protocol`'s tests only.
- The script tests (`scripts/tests/*.sh`) depend on no other process, clock or file: `probe.bash` gives each case its own scratch directory and drops the running check's knobs and lock fds.

## Seed slices

- The seeded suites (bot-game campaigns, fuzz tables, house-rule and many-seat games) are listed in `scripts/seed-slices.txt`, one `<unit> [<test path prefix>]` per line (`<unit> !<prefix>` keeps a part whole). Each test, and each case of a table, falls into one of n slices by a hash of its full name.
- `MTG_SEED_SLICE=k/n` runs slice k of n, `all` runs them whole. Unset, the gate runs slice `(commit mod 4) + 1` of 4 of the commit checked, so a rerun repeats the same tests and successive commits cover every slice; every other mode runs all. The gate prints `seed slice: k/n` and how many tests each sliced binary runs.
- A slice holds whole tests, so a campaign keeps every seed of its range: split a long campaign into cases (table sizes, deck families, seed ranges) rather than growing it. A test of a sliced suite may take up to 20 s.
- A failing test is printed with the command that runs it alone (`cargo test -p <crate> --test <binary> -- --exact <name>`) and the slice. A `for_each_seed` campaign prints its lowest failing seed: `MTG_FUZZ_SEED=<seed>` plays it alone, `MTG_FUZZ_FROM` shifts the seeds, `MTG_FUZZ_GAMES` resizes the campaign.

## Campaigns

- `cargo run --release -p mtg-testkit --example bot_campaign <seats> <first seed> [--games N] [--minutes M] [--slow MS] [--game-secs S]` plays seeded Commander bot games as a server table with auto-pass does, under every invariant, until the minutes (9) or the games are used up. It names each game before it starts and lists each fault with its seed: `FAULT` (a broken invariant, a refused answer with the question it answered, a game over its processor time or stopped by the watchdog), `PANIC`, `SLOW` (an answer over 250 ms of processor time) and `MEMORY` (a game that leaves over 400 MB behind).
- Run it under a memory limit (`ulimit -v 12000000`): a run that dies names its seed on its last line. Several runs side by side take seat counts or seed ranges of their own.

## Running

- The slow list `scripts/slow-tests.txt` names tests over 5 s (substrings of the test path, one per line). The gate passes them as `--skip`; `affected` and `all` run them. A test over 5 s not on the list (over 20 s in a sliced binary) is printed at the end with the 20 slowest tests and each binary's seconds.
- Automatic play cannot fall unnoticed: `automatic::` (`mtg-cli`, slow list) judges every Commander-legal card of the cached Oracle Cards file as `coverage --all` does and fails naming each card that joins `crates/mtg-cli/tests/fixtures/not_automatic.tsv`, the committed list of those that do not play automatically; `MTG_UPDATE_AUTOMATIC=1` rewrites it. The tests on the card cache (`automatic::`, `drafts::`, `hand_written::`, `fixture_real::`) read `MTG_REAL_DATA_DIR`, else `MTG_CACHE_DIR`, else the `mtg-cli` cache.
- The build is one `cargo test --no-run` of the selected crates; each test binary then runs as its own process from its crate folder with cargo's test environment and `--report-time`. Crates with doc tests also run `cargo test --doc`.
- `mtg-testkit` has one binary per family (`tests/<family>/main.rs`: `abilities`, `casting`, `combat`, `fuzz` (files A to L), `fuzz_mz` (M to Z), `game`, `mechanics`, `objects`, `plays`, and `cost`, whose one test counts allocations with dhat, which counts the whole process; helpers in `tests/common`, included with `#[path]`). A new file joins its mechanic's family, `mechanics` otherwise. `plays` runs the tables of real cards in `tests/plays/scripts/*.play`, one file per mechanic, written in the words `tests/plays/script.rs` explains; the cards come from the corpus fixtures, else from `tests/plays/cards.jsonl`; a card neither a rules file nor the compiler plays comes with its draft (`crates/mtg-cli/drafts`), whose failures are errors there. `PLAY_FILE=<path> cargo test -p mtg-testkit --test plays a_file_named -- --nocapture` plays one file, `PLAY_ONLY` one table of it.
- Binaries and the web checks run side by side in a thread budget: the cores (`MTG_TEST_THREADS`, default `nproc`) divided by the checks running, at least 4. Binaries start longest first by their last passing run (`~/.cache/mtg-check/unit-secs.full`; gate runs keep `unit-secs.gate`), each with 2 to 12 threads (`RUST_TEST_THREADS` fixes it). `MTG_ALONE_UNITS` names binaries that run one at a time after the rest (none by default). Compiles take the thread share (`CARGO_BUILD_JOBS` fixes it).
- A binary whose recorded tests weigh `MTG_SHARD_MIN` seconds (120) or more runs as shards `<binary>#<k>` of about `MTG_SHARD_TARGET` test-seconds (240), cut from its test list (seed slice and slow list applied) longest test first into the lightest shard. Each passing run keeps the seconds of its tests over 0.5 s in `~/.cache/mtg-check/test-secs`. A shard of one `mtg-testkit` campaign plays its seeds on one thread per 90 s of its record, 2 to 8 (`MTG_SEED_WORKERS`). A binary reports one line when its last shard ends; `MTG_CHECK_LOGS` keeps the logs of every process.
- Each binary of a Postgres crate (`mtg-db`, `mtg-server`, `mtg-cli`) gets a throwaway `postgres:17` container (`MTG_PG_IMAGE`) with `DATABASE_URL` set, since `sqlx::test` names its databases by test path and two runs on one server would collide. Without docker, or with `MTG_PG_SHARED=1`, they share `DATABASE_URL` one binary at a time under a machine-wide lock; the shards of that binary hold it together.
- The first failing binary stops the rest; the run ends with its failures. A process over `MTG_TEST_TIMEOUT` minutes (40) is killed and its tests running over 60 s are named.
- Stamps: every passed phase is recorded in `~/.cache/mtg-check/stamps`, keyed by content (the crate's and its workspace dependencies' sources, `Cargo.lock`, the toolchain, `.cargo`, `clippy.toml`, `.sqlx`; for `mtg-protocol` also `web/src/protocol`; for the web `web/`, the lock files and the node version). Docs change no key, worktrees with equal content share stamps, and a checked commit needs no new check to release. A gate pass leaves a `gate-test` stamp that `affected` does not accept.

## Dev table

`/dev/deal` plays a real game from a small description, by hand or by Playwright, on a development machine only.

```sh
MTG_BIND=127.0.0.1:8301 DATABASE_URL= MTG_DWELL_MS=0 cargo run -p mtg-server --example dev_table
MTG_SERVER_URL=http://127.0.0.1:8301 pnpm --dir web dev --port 6401
```

- `crates/mtg-server/examples/dev_table` is the real server and a second listener, the door (`MTG_DEV_TABLE_BIND`, default `127.0.0.1:8399`; the dev server reaches it through `MTG_DEV_TABLE_URL`). It is an example, so no image holds it, and it refuses an address other than this machine's. The page is a dev route (`features/table/deal`), which `devBuild.test.ts` keeps out of a production bundle.
- `/dev/deal` lists the named flows of `flows.json` and takes a description; `/dev/deal?flow=<id>&seat=<n>` deals one and opens a seat's link. `POST /dev-table` takes `{"flow": id}` or a description and answers `{game, seats: [{seat, token}]}`; `flows.json` is read at each request.
- A description is `{seats, turn, active, step, seed, commander, house_rules, records}`; only `seats` is needed, and the game starts in the first seat's main phase of turn 5. A seat is `{name, by, hand, library, graveyard, battlefield, commanders, life}`. `by` is `person` (its link), `passes` (every question gets the answer that decides least) or `bot`.
- A card is a corpus card's name, `"Forest*4"` for four; a permanent may be `{card, tapped, sick, counters: [["+1/+1", 2]], on: [seat, place]}`. A library left out is Forests.
- `records` holds Scryfall records of cards the corpus lacks: each plays the draft of its name (`crates/mtg-cli/drafts`), as if a player had approved it.
- `cargo test -p mtg-server --example dev_table` starts every named flow.
- `cargo run -p mtg-protocol --example question_words -- lines` (or `-- games 6 330`) counts the lines and questions that are not in the card's words ([ui-audit-abilities.md](ui-audit-abilities.md#words-of-the-questions)).

## Game modes and tournaments

End-to-end suites, in `crates/mtg-server/tests/it/` unless named otherwise.

| Area | Suite |
| --- | --- |
| Free-for-all Commander at 2 to 6 seats: lobby to result, handicaps, dropped sockets, spectators, record and replay | `pg_ffa_games.rs` |
| Replays: a film as every seat saw it, stored at the end, made later from an older log, served from every format | `films/shoot.rs`, `pg_films.rs`, `mtg-protocol` `film_types.rs` |
| Two-Headed Giant and 2v2/3v3 Commander: teams, turn order, shared life and loss, the team result | `pg_team_games.rs` |
| Bot tables at every level, free-for-all and teams | `bot_seats.rs`, `pg_bot_seats.rs` |
| Tournaments: sign-up, pairings, results, corrections, byes, drops, tiebreakers, elimination, team matches | `pg_tournaments.rs`, `src/tournaments/pairing.rs` |
| Spectators, reconnects, replays, house rules, the tutorial | `pg_spectators.rs`, `reconnect.rs`, `ws_games.rs`, `pg_replay.rs`, `house_rules.rs`, `tutorial.rs` |
| The Learn course: scripts and traces (server), steps, gate and placement (vitest), every lesson walked at 1920 × 1080, 1366 × 768 and 390 × 844 (Playwright) | `tutorial.rs`; `web/src/features/learn/*.test.ts`; `web/e2e/learn-course.spec.ts`, `web/e2e/learn-anchors.spec.ts` |
| Browser flows on the accounts server (`E2E_DATABASE_URL`): a tournament, watching and replays, the stats of a finished game, a Delves run to its first loot | `web/e2e/tournaments.spec.ts`, `web/e2e/watch-replay.spec.ts`, `web/e2e/stats-live.spec.ts`, `web/e2e/delves.spec.ts` |

Specs run side by side with ports of their own (`E2E_WEB_PORT`, `E2E_SERVER_PORT`, `E2E_DEV_WEB_PORT`, `E2E_ACCOUNTS_WEB_PORT`, `E2E_ACCOUNTS_SERVER_PORT`) and one client: `pnpm build` once, then `E2E_BUILT=1 pnpm exec playwright test <spec>` for each.

A test that waits for another piece of work is `#[ignore = "<piece>"]` and runs with `--include-ignored` once it lands.

## Costs

- Every crate but `mtg-core`, `mtg-import` and `mtg-db` depends on `mtg-cards`, so `affected` for a card or engine change selects nearly the whole workspace; a protocol change selects `mtg-protocol`, `mtg-stats`, `mtg-server` and the whole web check.
- The dev profile builds `mtg-core`, `mtg-engine` and `mtg-cards` at `opt-level = 3`: bot games and corpus walks spend their time there. `mtg-testkit` and `mtg-protocol` build at level 1: their bots, harness and views take a few percent of a game, so their tests run 2–4% slower than at level 3, and their test binaries build with less than half the instructions.
- A test process loads the built-in library once (`builtin::library()`); server tests find a card id by name with `common::oracle_id_of`. The `mtg-cards` integration tests load the fixture (about 11 000 Scryfall files) once per process (`tests/it/common/checks.rs`) and hand each test a copy. `common::compiled` compiles that corpus once per process on every core; corpus walks over every card (`proposal_merge`, `read_tier`, the drafts of `mtg-cli`) spread the cards over the cores, one at a time (`mtg_cli::drafts::par_map`: a few drafts take a thousand times as long as most), and the drafts tests read the drafts once per process. A sweep of seeded bot games plays each game on a core of its own (`asked_clause_sweep`).
- With the binaries in shards `affected` keeps every core busy: about 40 minutes of tests for the whole workspace on 24 cores, no process over 10 minutes, two thirds of it bot games (`Engine::apply`, mostly `priority_options`).

## Warm worktrees

`scripts/warm-target.sh` keeps a warm `target` per toolchain and commit in `~/.cache/mtg-cli/warm-target/<toolchain>-<commit>` (about 12 GB each; the newest `MTG_WARM_KEEP`, default 2, kept).

- `refresh [REF]` (orchestrator, after a green batch) runs the check's cargo calls on a clean copy of `main` and stores the `target`. The key digests `rustc -vV`, `rust-toolchain.toml`, `.cargo/config.toml`, `RUSTFLAGS` and the commit.
- `use` (first command of a new worktree) copies the entry closest to the checkout into `target` (reflinks, else read-only hardlinks for `.rlib`, `.rmeta` and `.so`, else a copy) and sets file times so cargo rebuilds only what changed. It refuses a non-empty `target` (`--replace` discards it) or a symlinked one.
- Cargo bakes the checkout's absolute path into several crates, so `refresh` and `run` work in a private namespace (`unshare -Urm`) where the checkout is bind-mounted at one fixed path. `run -- COMMAND...` runs a command there; `scripts/warm-bin/cargo` does it for a checkout with `target/.warm-target`, so `PATH=$PWD/scripts/warm-bin:$PATH` is all a warm worktree needs. Without namespaces `use` leaves `target` empty.
- A warm `target` serves the package selections it was built for (clippy of the workspace, the Postgres crates together, the other crates together); another selection rebuilds its dependencies. `MTG_WARM_BUILD` replaces the build command; `list` shows the entries.
