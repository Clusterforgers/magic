# Testing

How the checks run, what they test and how a new worktree gets a warm build.

## Commands

| Command | Who | Runs |
| --- | --- | --- |
| `scripts/check.sh gate` | agents, every commit; the release gate with the key e2e specs | fmt, clippy of the changed crates, `cargo check` of their dependents, the script tests, the tests of the changed crates without the slow list and with one seed slice of the seeded suites, the web checks when `web/` changed |
| `scripts/check.sh affected` | orchestrator, on `main` after a release | fmt, clippy, the script tests, every test of the changed crates and their dependents (slow list and every seed included), the web checks the diff needs |
| `scripts/check.sh all` | orchestrator, before a tag | everything, the whole web check included |
| `scripts/check.sh fast` | commit hook | fmt, `prettier --list-different` over the staged `web/` files (paths only; a failure names the files and `pnpm --dir web exec prettier --write <files>`; without `web/node_modules` it warns and passes), clippy, the script tests |

The gate is the fast check a release waits for: it aims at 10 to 15 minutes of wall clock for an engine and web change on an idle machine of 8 cores or more. What it leaves out (the slow list, the other seed slices, the dependents' tests) runs in `affected` on `main` after the release, so nothing drops out of the coverage, it only lands later. `check.sh` never runs the Playwright specs (`pnpm e2e`); the release gate runs the key specs beside it.

The script tests (`scripts/tests/*.sh`) depend on no other process, clock or file of the tree: `probe.bash` gives each its own scratch directory for temp files, locks and leases and drops the running check's knobs and lock fds, a held lock stays until the case releases it, units wait for each other instead of sleeping, and `check_select` leaves untracked files out of its diffs.

## Seed slices

- The seeded suites (bot-game campaigns, fuzz tables, house-rule and many-seat games) are named in `scripts/seed-slices.txt`, one line `<unit> [<test path prefix>]` per suite (a unit alone takes all its tests, `<unit> !<prefix>` keeps a part whole). Each test, and each case of a table, falls into one of n slices by a hash of its full name. A test of a listed suite may take up to 20 s; a longer one goes on the slow list.
- `MTG_SEED_SLICE=k/n` runs slice k of n of every listed suite, `MTG_SEED_SLICE=all` runs them whole. Unset, the gate runs slice `(commit mod 4) + 1` of 4, taken from the commit checked (`HEAD`, or the second commit of `gate BASE HEAD`): a rerun on one commit runs the same tests, and successive commits cover every slice. `affected`, `all` and `rust` run every slice; a run of one slice leaves a `gate-test` stamp.
- The gate prints `seed slice: k/n` with its plan, and for each sliced binary how many of its tests the slice runs. A sliced binary gets the exact names of its slice (`--exact`), the slow list applied to the names.
- A slice is a set of whole tests: a campaign keeps every seed of its range, so its totals and its "each mechanic occurs" checks hold as written. A suite slices by its cases, so a long campaign is better split into cases (table sizes, deck families, seed ranges) than grown.
- A failing test is printed with the cargo command that runs it alone (`cargo test -p <crate> --test <binary> -- --exact <name>`); the seeds of a test are fixed, so that is the same run. The check also prints the slice (`MTG_SEED_SLICE=k/n scripts/check.sh gate` repeats it). A campaign of `for_each_seed` prints its lowest failing seed; `MTG_FUZZ_SEED=<seed>` plays that seed alone (the campaign's totals then count one game), `MTG_FUZZ_FROM` shifts a campaign to new seeds and `MTG_FUZZ_GAMES` resizes it.

- A diff is taken against the merge-base with `origin/main` (`gate BASE` and `affected BASE` name another); `--list` prints the selection and exits. A change to the check scripts alone selects no crate in the gate and every crate in `affected`. A change to `web/src/protocol` (bindings, fixtures) selects the tests of `mtg-protocol`, which read those files, and not its dependents.
- The slow list `scripts/slow-tests.txt` names the tests over 5 s (about 10 s on a loaded machine; substrings of the test path, one per line, a case table by its function). The gate passes them to the test binaries as `--skip`; `affected` and `all` run them. A test over 5 s that ran and is not on the list (over 20 s in a sliced binary) is printed with its seconds at the end of the run, followed by the 20 slowest tests of the run and the seconds of every test binary.
- The test build is one `cargo test --no-run` of the selected crates. Each test binary then runs as its own process from its crate folder with the environment cargo gives a test (`CARGO_MANIFEST_DIR`, `CARGO_PKG_*`, `CARGO_BIN_EXE_*`) and with `--report-time`, so the feature set of the build is the one tested. A crate with doc tests also runs `cargo test --doc`.
- `mtg-testkit` splits its integration tests into eight binaries by family (`tests/<family>/main.rs`: `abilities`, `casting`, `combat`, `fuzz` and `fuzz_mz` (the files from A to L and from M to Z), `game`, `mechanics`, `objects`; shared helpers in `tests/common`, included with `#[path]`), so one test edit rebuilds one family and the families run side by side. A new file joins the family of its mechanic, and `mechanics` takes what fits no other; `cargo test -p mtg-testkit <name>::` runs one file.
- Test binaries and the web checks run side by side within a thread budget: the cores (`MTG_TEST_THREADS`, default `nproc`) divided by the checks running (a check blocked only on the Postgres lock does not count), at least 4. The binaries start longest first by the seconds of their last passing run (`~/.cache/mtg-check/unit-secs.full`, shared by every worktree; a gate or seed-slice run, which skips tests, keeps its seconds in `unit-secs.gate`), each with its share of the waiting seconds of the free threads, between 2 and 12, so the long tail does not run on a few threads; a binary without a recorded run takes a third of the free threads, the biggest first (`RUST_TEST_THREADS` fixes the count). A binary starts when its threads are free. The web checks start first and run while the Rust phases compile. Outside `gate` the heaviest binaries (`mtg-testkit::fuzz`, `fuzz_mz`, `mtg-cards::it`; `MTG_ALONE_UNITS` replaces the list) run one at a time on the whole share after the others, so their long tail does not starve beside them and the run cap still means a hung test.
- `sqlx::test` names a test database after the test path alone, so two runs of one test on one server drop each other's database. Each binary of the Postgres crates (`mtg-db`, `mtg-server`, `mtg-cli`) therefore gets a throwaway `postgres:17` container of its own (data in memory, a random local port, `DATABASE_URL` set for the binary, removed when the binary ends and stopping itself after the run cap): those binaries run side by side and checks of different worktrees never wait on each other. Without docker, or with `MTG_PG_SHARED=1`, they share `DATABASE_URL` and run one at a time under a machine-wide file lock.
- The first failing binary kills the rest. The run ends with the failure section of that binary and the names of the failing tests; a binary over `MTG_TEST_TIMEOUT` minutes (40) is killed and the tests that ran over 60 s are named.
- Every phase result is a stamp in `~/.cache/mtg-check/stamps`, keyed by content: the sources of the crate and of its workspace dependencies, `Cargo.lock`, the toolchain, `.cargo`, `clippy.toml`, the Postgres crates' `.sqlx`, and for the tests of `mtg-protocol` the fixtures and bindings in `web/src/protocol`; the web key hashes `web/`, the lock files and the node version. Docs and unrelated crates do not change a key, so a merge reruns only the crates whose key changed, worktrees with equal content share stamps, and a checked commit needs no new check for a release. The working tree is hashed with a temporary index (tracked and untracked files, not ignored ones); `--force` reruns. A gate pass leaves a `gate-test` stamp that `affected` does not accept.

## Game modes and tournaments

End-to-end suites of the game modes, in `crates/mtg-server/tests/it/` unless named otherwise.

| Area | Suite |
| --- | --- |
| Free-for-all Commander at 2, 3, 4 and 6 seats: lobby to result over sockets, handicaps, replaced and dropped sockets, a spectator, the record and the replay | `pg_ffa_games.rs` |
| Two-Headed Giant and 2v2/3v3 team games of Commander: teams shown, turn order, draws, land plays, shared life and loss, the team result | `pg_team_games.rs` |
| Bot tables at every level, free-for-all and in teams | `bot_seats.rs`, `pg_bot_seats.rs` |
| Tournaments: sign-up, pairings, match games, results from played games, corrections, byes, drops, tiebreakers, elimination, team matches | `pg_tournaments.rs`, `src/tournaments/pairing.rs` |
| Spectators, reconnects, replays, house rules and handicaps, the tutorial | `pg_spectators.rs`, `reconnect.rs`, `ws_games.rs`, `pg_replay.rs`, `house_rules.rs`, `tutorial.rs` |
| The Learn course: every lesson played by its script with the traces the web lessons are tested on (server); the steps over the traces, the gate and the placement (vitest); every lesson walked by pressing what is lit, at 1920 × 1080, 1366 × 768 and a 390 × 844 phone (Playwright) | `tutorial.rs`; `web/src/features/learn/*.test.ts`; `web/e2e/learn-course.spec.ts`, `web/e2e/learn-anchors.spec.ts` |
| Browser flows on the accounts server (`E2E_DATABASE_URL`): a tournament, watching and replays, a Delves run from its lobby through the first boss fight to the loot | `web/e2e/tournaments.spec.ts`, `web/e2e/watch-replay.spec.ts`, `web/e2e/delves.spec.ts` |

A test that waits for another piece of work is `#[ignore = "<piece>"]` and runs with `--include-ignored` once it lands.

## Costs

- Every card file lives in `mtg-cards`, and every crate except `mtg-core`, `mtg-import` and `mtg-db` depends on it, so `affected` for one card or engine change selects nearly the whole workspace; the gate tests the changed crate only. A protocol change selects `mtg-protocol`, `mtg-server` and the whole web check.
- `mtg-cards` builds with `opt-level = 3` in the dev profile (like the engine crates): its tests parse the whole card corpus.
- Each test process loads the built-in library once (`OnceLock`, `builtin::library()`, read-only and shared), so one process per test (nextest) pays the load per test; libtest in one process pays it once.
- Server tests look a card id up by name through `common::oracle_id_of`, which parses the corpus once per process.
- The `mtg-cards` integration tests read the repository's fixture (about 11 000 Scryfall files) and load its card directory once per process (`Corpus::records_with_files`, `printed`, `library` in `tests/it/common/checks.rs`) and hand each test a copy; a corpus a test copies and changes is read from its own files.
- A test over 5 s belongs on `scripts/slow-tests.txt`; the long tail of slow and fuzz tests decides the wall clock of `affected`.

## Warm worktrees

`scripts/warm-target.sh` keeps a warm copy of `target` per toolchain and commit in `~/.cache/mtg-cli/warm-target/<toolchain>-<commit>` (about 12 GB each) and starts a new worktree from it.

- `refresh [REF]` (orchestrator, after a green batch) extracts `main` into a clean directory, runs the cargo calls of `scripts/check.sh` there (clippy of every target, then the test builds of the Postgres crates and of the other crates) and stores the `target`. It keeps the newest two entries and names the older ones before removing them. The key is the digest of `rustc -vV`, `rust-toolchain.toml`, `.cargo/config.toml` and `RUSTFLAGS` plus the commit.
- `use` (first command of a new worktree) picks the entry of this toolchain whose commit differs from the checkout in the fewest files and copies it into `target`: reflinks where the filesystem has them, else hardlinks for `.rlib`, `.rmeta` and `.so` outputs (read-only in the cache, so a write in place fails instead of changing every worktree) and a copy for the rest, else a plain copy. Cargo rebuilds a crate whose source is newer than its artifacts, so `use` sets the time of every file and directory equal to the entry's commit to that commit's time and the time of every changed or untracked file to now.
- Cargo bakes the absolute path of the checkout into `mtg-cards` (`include_str!` of every card file, `OUT_DIR`), `mtg-cli`, `mtg-db`, `mtg-server` and `mtg-testkit` (`CARGO_MANIFEST_DIR`) and into everything that depends on them: a copy at another path rebuilds most workspace crates. `refresh` and `run` therefore work in a private user and mount namespace (`unshare -Urm`) where the checkout is bind-mounted at one fixed directory (`<cache>/ws`), and the same copy is up to date there. Without namespaces `use` leaves `target` empty.
- `run -- COMMAND...` runs a command that way. `scripts/warm-bin/cargo` is a `cargo` that does it for a checkout with `target/.warm-target`; with `scripts/warm-bin` first in `PATH` a warm worktree needs no other change. Test binaries of a warm worktree find their fixtures only inside the namespace.
- Cargo unifies dependency features per package selection, so a warm `target` serves the selections it was built for: clippy of the workspace, all other crates together and the Postgres crates together. Another selection (one crate) builds its dependencies again, as in a cold worktree. `MTG_WARM_BUILD` replaces the build command.
- `use` refuses a `target` that is not empty (`--replace` discards the worktree's own `target` only) and a symlinked one, and `refresh` removes only entries of its own cache.
