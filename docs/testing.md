# Testing

How the checks run, what they select, and how a new worktree starts from a warm build.

| Looking for | Section |
| --- | --- |
| Which check do I run, and who runs which? | [Commands](#commands) |
| Where does a new test go? | [Test binaries](#test-binaries) |
| A test is slow, or fails only in a slice | [Slow tests](#slow-tests), [Seed slices](#seed-slices) |
| Does every Commander card still play automatically? | [Slow tests](#slow-tests), `automatic::` |
| Repeat a seeded failure, hunt with many bot games | [Seed slices](#seed-slices), [Campaigns](#campaigns) |
| Read whole games against the rules | [Judged games](#judged-games) |
| How does a run use cores, memory and Postgres? What makes it skip a phase? | [Running](#running) |
| Why does a card's verdict not change? | [Kept verdicts](#kept-verdicts) |
| A walk names my card | [Card walks](#card-walks) |
| Try one situation at a real table | [Dev table](#dev-table) |
| Which suite covers a game mode? | [Game modes and tournaments](#game-modes-and-tournaments) |
| Where do build and test time go? | [Build](#build), [Costs](#costs) |
| Start a new worktree warm | [Warm worktrees](#warm-worktrees) |

## Commands

| Command | Who | Runs |
| --- | --- | --- |
| `scripts/check.sh fast` | commit hook | fmt, `prettier --list-different` over the staged `web/` files (without `web/node_modules` it warns and passes), clippy, the script tests |
| `scripts/check.sh gate [BASE]` | agents; the release gate | fmt, clippy of the changed crates, `cargo check` of their dependents, the script tests, the changed crates' tests without the slow list and with one seed slice, the web checks when `web/` changed |
| `scripts/check.sh affected [BASE]` | orchestrator, on `main` after a release | fmt, clippy, the script tests, every test of the changed crates and their dependents (slow list and every seed slice), the web checks the diff needs |
| `scripts/check.sh release [BASE]` | orchestrator, before a tag | the gate, and every test of the card crates (`mtg-cards`, `mtg-cli`) with their slow ones when the diff reaches them, in one schedule |
| `scripts/check.sh rust` | anyone | `fast` plus every cargo test |
| `scripts/check.sh web` | anyone | the web checks only |
| `scripts/check.sh all` | orchestrator, before a tag | everything |

- The gate aims at 10 to 15 minutes for an engine and web change on an idle 8-core machine. What it leaves out runs in `affected` on `main` after the release, so coverage only lands later. `check.sh` never runs Playwright; the release gate runs the key specs beside it.
- The diff is taken against the merge-base with `origin/main` (`BASE` names another; `gate BASE HEAD` compares two commits). `--list` prints the selection and exits; `--force` reruns phases that passed; `--stop` ends at the first failure (`fast` always does). A change to the check scripts alone selects no crate in the gate and every crate in `affected`; a change to `web/src/protocol` selects `mtg-protocol`'s tests only.
- `node scripts/doc-links.mjs` names every dead pointer into `docs/`, from the notes and from comments in code, and fails on one.
- `node scripts/order-lists.mjs` rebuilds the two lists, `docs/ROADMAP.md` and `docs/cards-backlog.md`, from `research/order.tsv` (`--dry` only tells what it would do).
- The script tests (`scripts/tests/*.sh`) depend on no other process, clock or file: `probe.bash` gives each case its own scratch directory and drops the running check's knobs and lock fds.

## Seed slices

- The seeded suites (bot-game campaigns, fuzz tables, house-rule and many-seat games) are listed in `scripts/seed-slices.txt`, one `<unit> [<test path prefix>]` per line (`<unit> !<prefix>` keeps a part whole). Each test, and each case of a table, falls into one of n slices by a hash of its full name.
- `MTG_SEED_SLICE=k/n` runs slice k of n, `all` runs them whole. Unset, the gate runs slice `(commit mod 4) + 1` of 4 of the commit checked, so a rerun repeats the same tests and successive commits cover every slice; every other mode runs all. The gate prints `seed slice: k/n` and how many tests each sliced binary runs.
- `MTG_PAYMENT_CASES=n` sets the cases of every payment property (`mana.rs`, 512 without it): `MTG_PAYMENT_CASES=60000 cargo test -p mtg-engine --lib mana::tests`.
- A slice holds whole tests, so a campaign keeps every seed of its range: split a long campaign into cases (table sizes, deck families, seed ranges) rather than growing it. A test of a sliced suite may take up to 20 s.
- A failing test is printed with the command that runs it alone (`cargo test -p <crate> --test <binary> -- --exact <name>`) and the slice. A `for_each_seed` campaign prints its lowest failing seed: `MTG_FUZZ_SEED=<seed>` plays it alone (after `ulimit -v 12000000` in that shell, so that it cannot eat the memory), `MTG_FUZZ_FROM` shifts the seeds, `MTG_FUZZ_GAMES` resizes the campaign.

## Campaigns

- `cargo run --release -p mtg-testkit --example bot_campaign <seats> <first seed> [--games N] [--minutes M] [--slow MS] [--game-secs S]` plays seeded Commander bot games as a server table with auto-pass does, under every invariant, until the minutes (9) or the games are used up. It names each game before it starts and lists each fault with its seed: `FAULT` (a broken invariant, a refused answer with the question it answered, a game over its processor time or stopped by the watchdog), `PANIC`, `SLOW` (an answer over 250 ms of processor time) and `MEMORY` (a game that leaves over 400 MB behind).
- Run it under a memory limit (`ulimit -v 12000000`): a run that dies names its seed on its last line. Several runs side by side take seat counts or seed ranges of their own.

## Judged games

A judge reads whole games against the Oracle texts and the Comprehensive Rules, which finds what no check of a single card sees: the trigger that did not happen.

- `cargo run -p mtg-testkit --example judge_record <folder> [first] [last] [--turns N] [--level easy|normal|hard]` plays Commander games of bots with fixed seeds and writes each as `game-NN.md` (the protocol) and `cards-NN.md` (the Oracle text of every card seen outside a library); `--decks` prints the tables alone, `--names` every card of them, the form of the fixture `tests/fixtures/judge_tables.tsv`.
- The protocol tells each step, spell, ability, target, payment, trigger with its source, death, damage, life change and counter, what the active player was offered and refused, the exert, band or enlist an attack was offered and did not take, and the table as it changes. Changed damage names the amount before and the permanents whose effects change damage, a repeated trigger the permanents that repeat it, and a missing target what it has to be (`words/behind.rs`). A panic ends it with `== END: PANIC`.
- Every event, ability, question and answer has words (`record/words.rs`, `words/events.rs` for what happens, `words/changes.rs` for what lasts and ends, `words/questions.rs` for what is asked, `words/quoted.rs` for the printed line that holds an ability): an optional effect is told by its clause, a choice taken without a question says so, a refusal says what is lacking, and a mana ability is never told as on the stack. A value without words of its own is told by `record/plain.rs`, which reads its debug form. What had no words is printed as `no words for ...`; the game family's `judge_record::` plays a game of each family of decks and fails on any such gap, and on an event of the engine that no source of the record names.
- `--lists <deck folder> [--seats N]` plays decks people built, up to four at a table, each once before one plays again: a folder of plain lists, one file a deck, each a commander (under a header or as the first card; a second partner may follow) and card names as any deck site exports them. A card without a record in the repository is looked up in the card download (`MTG_CACHE_DIR`), else a basic land takes its place. The head of the record names such cards, those the engine does not play automatically and a list that is not 100 cards long. `--tables pod*16,giant*4,duel*4` plays that many games of each kind from one pile of lists, numbered from `[first]` on; `--support` prints how well the engine plays each of their cards. The folder of the lists and that of the records lie outside the repository; the example refuses others.
- Games 1 to 24 are the first round's (precons, real lists and built decks). Games 25 to 72 are the second round's: decks built of cards no earlier table held, drafts included, eight tables of each of six kinds (theft and copies, enchantments that change rules, graveyard, counters and planeswalkers, tokens and sacrifice, spells cast out of turn and from other zones).
- Games 73 to 120 are the third round's: eight duels and eight Two-Headed Giants, mostly between the printed precons of `mtg-campaign`, and 32 pods of precon-shaped decks (the cards of one Commander product in one color identity, the lands and staples such a deck has, then what is played most), with the cards no earlier table held first.
- Games 301 to 324 are the first half of the fourth round: sixteen pods, four Two-Headed Giants and four duels between decks people have saved, whose lists stand in no file of the repository.
- From game 25 on one seat (the game's number modulo the seats) draws one decision in six among the plays offered and answers the questions of that play at random, which shows ways of playing no bot chooses. The protocol marks such a play `DRAWN`.
- A game is read turn by turn by a reader who sees the protocol and the Oracle texts alone, a second reader judges every finding, and every judged turn is recorded, also the right ones: `research/judge-1.tsv`, `judge-2.tsv`, `judge-3.tsv`, `judge-4a.tsv` and `judge-4b.tsv` (game, turn, events judged, findings, from the second on also the plays drawn); `research/judge-1.md`, `judge-2.md`, `judge-3.md`, `judge-4a.md` and `judge-4b.md` hold the measures.

## Slow tests

- The slow list `scripts/slow-tests.txt` names tests over 5 s (substrings of the test path, one per line). The gate passes them as `--skip`; `affected` and `all` run them. A test over 5 s not on the list (over 20 s in a sliced binary) is printed at the end with the 20 slowest tests and each binary's seconds.
- Automatic play cannot fall unnoticed: `automatic::` (`mtg-cli`, slow list) judges every Commander-legal card of the cached Oracle Cards file as `coverage --all` does and fails naming each card that joins `crates/mtg-cli/tests/fixtures/not_automatic.tsv`, the committed list of those that do not play automatically; `MTG_UPDATE_AUTOMATIC=1` rewrites it. The tests on the card cache (`automatic::`, `drafts::`, `hand_written::`, `fixture_real::`) read `MTG_REAL_DATA_DIR`, else `MTG_CACHE_DIR`, else the `mtg-cli` cache. A cloud session has no card download, so they fail or skip there.

## Test binaries

- The integration tests of a crate share one binary (`tests/it/main.rs`). `mtg-testkit` has one per family instead (`tests/<family>/main.rs`, helpers in `tests/common`, included with `#[path]`): `abilities`, `casting`, `combat`, `fuzz` (files A to L), `fuzz_mz` (M to Z), `game`, `mechanics`, `objects`, `plays`, `walks` and `cost`, whose one test counts allocations with dhat, which counts the whole process. A new file joins its mechanic's family, `mechanics` otherwise.
- `plays` runs the tables of real cards in `tests/plays/scripts/*.play`, one file per mechanic, written in the words `tests/plays/script.rs` explains. The cards come from the corpus fixtures, else from `tests/plays/cards.jsonl`; a card neither a rules file nor the compiler plays comes with its draft (`crates/mtg-cli/drafts`), whose failures are errors there. `PLAY_FILE=<path> cargo test -p mtg-testkit --test plays a_file_named -- --nocapture` plays one file, `PLAY_ONLY` one table of it.
- A test that waits for another piece of work is `#[ignore = "<piece>"]` and runs with `--include-ignored` once it lands.
- A limit on work counts the processor time of its thread (`mtg_testkit::stopwatch::Stopwatch`: `worked`; `awake` for a span that may also sleep), so a busy computer fails none. The clock measures only waits for another process or a refill, times that are only printed, and times compared with a wait the product itself has.
- A server test finds a card id by name with `common::oracle_id_of`. A walk over every card is cut into parts the shards share out ([Kept verdicts](#kept-verdicts)); another loop over many cards spreads over the cores (`mtg_cards::cores::par_map`), and a sweep of seeded bot games plays each game on a core of its own.

## Build

- The build is one `cargo build --tests --examples --keep-going` of the selected crates, which `cargo test` shares; each test binary then runs as its own process from its crate folder with cargo's test environment and `--report-time`. Crates with doc tests also run `cargo test --doc`.
- `mtg-features` holds no code: every crate has it as a development dependency, and its manifest asks shared libraries for the features the whole workspace gives them (`ts` is on by default in the crates that have it), so `cargo test -p <crate>` finds the libraries of a workspace build and compiles only its own tests. `scripts/lib/build-units.mjs <crate>..` names the libraries that differ; `scripts/tests/check_features.sh` holds it for every crate but `mtg-db`, `mtg-cli` and `mtg-server`, whose web libraries differ.
- Clippy (in `target/lint`, a target of its own, so neither waits for the other's lock), then the `cargo check` of the dependents, and the script tests run as units beside the test build.
- The dev profile builds `mtg-core`, `mtg-engine` and `mtg-cards` at `opt-level = 3`, because bot games and corpus walks spend their time there, and so the libraries a card is judged with (JSON, text search, digests, the allocator). `mtg-testkit` and `mtg-protocol` build at level 1: their bots, harness and views take a few percent of a game, so their tests run 2–4% slower than at level 3, and their test binaries build with less than half the instructions. The `mtg-cards` and `mtg-cli` test binaries use the allocator of the server.

## Running

- **Threads**: binaries and the web checks run side by side in a thread budget: the cores (`MTG_TEST_THREADS`, default `nproc`) divided by the checks running, at least 4. Binaries start longest first by their last passing run (`~/.cache/mtg-check/unit-secs.full`; gate runs keep `unit-secs.gate`), each with 2 to 12 threads (`RUST_TEST_THREADS` fixes it). `MTG_ALONE_UNITS` names binaries that run one at a time after the rest (none by default). Compiles take the thread share (`CARGO_BUILD_JOBS` fixes it).
- **Memory**: the units running together take at most four fifths of the computer's memory (`MTG_TEST_MEMORY` in MiB replaces what it has), divided by the checks running. A unit counts the most it took in earlier runs (`~/.cache/mtg-check/unit-mem`), 1 GiB without a record, and one that needs more than the budget runs alone.
- **Shards**: a binary whose recorded tests weigh `MTG_SHARD_MIN` seconds (120) or more runs as shards `<binary>#<k>` of about `MTG_SHARD_TARGET` test-seconds (240), cut from its test list (seed slice and slow list applied) longest test first into the lightest shard. Each passing run keeps the seconds of its tests over 0.5 s in `~/.cache/mtg-check/test-secs`. A shard of one `mtg-testkit` campaign plays its seeds on one thread per 90 s of its record, 2 to 8 (`MTG_SEED_WORKERS`). A binary reports one line when its last shard ends; `MTG_CHECK_LOGS` keeps the logs of every process.
- **Postgres**: each binary of a Postgres crate (`mtg-db`, `mtg-server`, `mtg-cli`) gets a throwaway `postgres:17` container (`MTG_PG_IMAGE`) with `DATABASE_URL` set, because `sqlx::test` names its databases by test path and two runs on one server would collide. Without docker, or with `MTG_PG_SHARED=1`, they share `DATABASE_URL` one binary at a time under a machine-wide lock; the shards of that binary hold it together.
- **Failures**: a run goes on after a failure: a red clippy still lets the tests run, a crate that does not build leaves the others to build and run, and a failing binary leaves the rest. The run ends red with one list of what failed (phases, tests by name, specs, tests that never finished); `--stop` ends it at the first instead. A process over `MTG_TEST_TIMEOUT` minutes (40) is killed and its tests running over 60 s are named.
- **Stamps**: every passed phase is recorded in `~/.cache/mtg-check/stamps`, keyed by content (the crate's and its workspace dependencies' sources, `Cargo.lock`, the toolchain, `.cargo`, `clippy.toml`, `.sqlx`; for `mtg-protocol` also `web/src/protocol`; for the web `web/`, the lock files and the node version). Docs change no key, worktrees with equal content share stamps, and a checked commit needs no new check to release. A gate pass leaves a `gate-test` stamp that `affected` does not accept.

## Kept verdicts

A verdict on a card (what its rules read back as, what the checker finds with a draft, whether the compiler's merge comes out whole) is kept between runs and taken again only while nothing it hangs on changed (`crates/mtg-cards/tests/it/common/kept.rs`, which `mtg-cli` includes).

- Key: `READ_BACK_VERSION` (every source of `mtg-cards` and `mtg-core` with the word tables they take in, tests aside, and the predefined tokens), the source of the test that judges and `Cargo.lock` name a file of `~/.cache/mtg-check/verdicts` (`MTG_VERDICTS_DIR`); the card's rules, its printed text, the known card names found in either and what the engine runs name a line of it. A change of a card judges that card, a change of a type, a reader, a writer or a word table every card. The newest eight files of a kind stay; a torn or changed line is no verdict.
- `scripts/verdicts.sh compare` judges every card again and fails on a kept verdict that differs from the fresh one; `fresh` judges every card and keeps nothing (`MTG_VERDICTS=compare`, `fresh`). Run the first now and then: a verdict that differs means its key misses something.
- `tests/it/kept_verdicts.rs` changes one input of each kind and sees the right cards judged again; it fails when a source takes in a kind of file the version does not read (`crates/mtg-cards/build/version.rs`).
- A walk over every card is cut into parts, a test each (`#[values(..)] part`), which the runner spreads over the shards; a part judges its cards on its own thread. The shards are sized by what judging took, not by a run that found the verdicts kept (`judging-secs` in the folder).

## Card walks

`mtg-testkit`'s `walks` binary plays every card of the corpus and every draft on made boards and looks for what no play of one card shows, whatever the card says. Each walk is cut into 48 parts, a test each, with fixed seeds; `scripts/seed-slices.txt` gives the gate a quarter of them.

| Walk | What it holds against what | CPU over all cards |
|---|---|---|
| `offered` | on eleven boards (empty, crowded, artifacts, a filled graveyard, a card on the stack, an opponent with the card, three players with a creature or two each, and four with 0 to 4 lands): a play left out of the offer for its cost or targets is announced anyway (`Engine::announce_anyway`) and must fail, an offered one must reach its end in some way | 10 min |
| `firsts` | every mode, target, X, way, cost and card the first questions of an announcement offer, one after the other on six of those boards, leads to a finished announcement in some way (CR 601.2b, 601.2c, 602.2b) | 2 min |
| `leaves` | an ability resolves and its source leaves, or its source leaves and it resolves (exile, hand, graveyard): the outcome is the same (CR 113.7a, 608.2h) | 11 min |
| `alone` | the same with everything else its controller has in play but the lands, for abilities whose effects speak of no other permanent | 18 min |
| `doubled` | under Anointed Procession a spell or ability leaves twice the tokens it leaves without, alike in all but size, now and by the next turn | 7 min |
| `zones` | the hand's ways to play a card (whole, face, land) are offered from the graveyard, the top of the library and exile under a permission, and for free | 4 min |
| `ways` | a trigger on a card that changes zones fires for every way between its two zones, or for none: 25 ways, among them destroyed, sacrificed as a cost, milled, cast from a graveyard and countered (CR 603.6) | 1 min |
| `logs` | while nobody acts, a step does only its turn-based actions, state-based actions and triggers, and no turn-based action after the abilities of the step went on the stack (CR 117.5, 703.4) | 8 min |
| `rounds` | all players do a step of a resolution before any does the next (CR 101.4) | with `logs` |
| `silent` | every activated ability of a permanent in play is offered or refused with a reason | 1 min |
| `mates` | the abilities of a permanent that wait for a step go on the stack as often, in the same steps, under either player of a Two-Headed Giant team (CR 805.4); with the boards of two teammates exchanged, what a step of the other team's permanent does to them is exchanged | 4 min |
| `means` | a "you may" is asked again with the hands, the graveyards, the other permanents, the counters or the source gone while its ability waits: a yes the engine takes does something (CR 608.2d) | 11 min |
| `least` | a question of a step's own takes no card for an answer only where the text lets the player choose none | with `logs` |
| `mana_costs` | every mana ability whose cost takes other permanents or cards pays for a spell by hand on a board with several of each: the player is asked what it takes (CR 605.3a, 601.2h) | 1 min |
| `floated` | what a player floats by hand, the lands first and then the card's own mana abilities, pays for a spell that is offered before anything is tapped (CR 601.2g, 605.3a) | 10 s |
| `spared` | beside a permanent that can't be sacrificed no choice that ends in a sacrifice offers it (CR 701.21a, 608.2d) | 2 min |
| `around` | every card in the situations in which proven cards went wrong, beside the same game without: another player's permanent taken over, an opponent with hexproof, a spell that costs one more, a combat without attackers before it, a third player who has left. Where the text says nothing of it nothing else changes (CR 108.3, 118.8a, 505.1a, 702.11c, 800.4a) | stolen 1 minute, costlier about 25, hexproof 32, departed about 80 |
| `beside` | every card beside two cards that undo each other, against the same game without: costs one more and one less, creatures +1/+1 and -1/-1, replacements that make an amount what it was, a permission given twice (CR 601.2f, 613.4c, 614.6, 601.3) | evened 45 min, sized 45, same_amount 45, twice 45 |
| `gone` | a trigger that sees a permanent exiled from the battlefield and waits for any way out sees it leave the game with its owner (CR 603.6c, 800.4a) | 10 s |
| `wards` | an opponent's spell and an opponent's ability aim at every permanent the pool gives ward: the cost is asked, a refusal counters what aimed and a payment lets it through (CR 702.21a) | 1 min |
| `same` (`needless`, `copied`, `phased`) | two games that must go alike, step by step: beside a permission nobody needs, as a card and as a token copy, phased in as the untap step begins or just before (CR 609.4b, 707.2, 502.1; `research/same.md`) | 50 min |
| `same` (`games_go_alike`) | whole games of four bots, and the same with the seats turned one place round the table (CR 101.4); `SAME_GAMES=<n>` plays n a part, `SAME_GAME=<seed>` prints one | 4 min |
| `happened` | every card, cast and in play, goes on for 90 random answers under every invariant on two tables: every creature regenerates, Notion Thief takes the draws and nobody gains life and no counter is put; or the players' creatures are exchanged and what dies is exiled; or the card belongs to a third player who leaves in the middle (CR 614.6, 608.2h, 800.4a) | 95 min |
| `turned_over` | a card cast on a table and on the same with every permanent in the opposite order does the same: what an effect does to several objects at once does not depend on which comes first (CR 608.2f) | 3 min |
| `once` | no second target is asked for as a question of its own where the first answer has no bearing on it (CR 601.2c); `WALK_REPORT=<path>` lists every question that follows another with nothing learnt between, by its cause (`research/once.md`) | 30 min |

- On four cores a gate slice of a walk takes 15 to 70 seconds, all of them together about four minutes; the release run takes them whole.
- Random answers differ between two runs, so a difference counts only when no answer of one side leads where an answer of the other does.
- A difference the rules ask for stands in `accepted.rs` (`leaves`, `floated`, `mates`) or `ACCEPTED` (`doubled`) with its rule: a kind read from the ability's own rules, or a card by name when another of its abilities is the reason. A new right card that a walk cries at gets a row there.
- `WALK_ONLY="Name;Name" cargo test -p mtg-testkit --test walks leaves::` walks those cards in part 0. `WALK_REPORT=<path>` writes the findings of each part to `<path>.<walk>.<part>` instead of failing, for sorting by cause. `WALK_ACCEPTED=1` shows the accepted differences of `leaves` too.

## Steps that do nothing

`cargo run -p mtg-testkit --example idle_steps -- <out> <seeds> <rules folder>..` plays every rules file of the folders in the smoke gate and writes what came to nothing in all of a card's games (`smoke/idle.rs`), read from the log: a spell or ability that resolved eight times or more and never changed, showed or named anything, and a step that was handed something as often, by an earlier step or as a target, and never did anything with it. `IDLE_ONLY=<file>` plays the slugs it lists alone.

- A row says `nothing`, or `seldom` where what came to nothing reads what happened earlier in the turn: the bots seldom make that in time, so these are read last. A price nobody ever paid stays `nothing`: some are prices nobody can pay.
- Its tables hold what the card's rules speak of (`smoke/seats.rs`): a commander, the card itself when it works from the command zone; three poison counters a seat in the games of odd seeds; the cards it conjures. What looks outside the game is not named, since a Commander game has nothing there (CR 903.11).
- It finds causes no check of the text and the rules sees: an object that has moved on, a filter that looks in the wrong zone, a value nobody keeps, a condition that can't be true.
- It accuses no card: a reader looks at each, since bots seldom make some boards (a creature dying before the spell that asks for it). `research/smoke-idle.md` says how many faulty and right cards it names.
- A trigger that never triggers is not named: rare events make it as frequent on right cards as on faulty ones.

## Cards with something in the way

A rules file can read a stand-in: a value equal to the right one on a clean table, and different once an event is replaced, prevented or impossible, a permanent is controlled by another than its owner, or another permanent acts at the same time. Green tests and a reader of the rules pass it; a play with that thing on the table does not (`research/stand-ins.md`).

- `clblind_r0.play` to `clblind_r12.play`, `clblind_sample.play` and `clunp_0.play` to `clunp_3.play` are what blind readers wrote down from text and rulings before they saw a rules file (`research/writers-16.md`). A draft is promoted after such a reading only.
- `cl17_rulings.play` plays the causes a blind reading found, each by its ruling and with a near miss; `cl17_readings.play` what the readers of `research/writers-17.md` wrote down before they saw a rules file.
- `cl18_rulings.play` and `cl18_readings.play` are the same for the readers of `research/writers-18.md`.
- `cl19_rulings.play`, `cl19_proven.play` (150 proven cards drawn at random) and `cl19_readings.play` (drafts) are the same for the readers of `research/writers-19.md`, which also says what holds each cause found.
- `cl20_rulings.play` and `cl20_proven_0.play` to `cl20_proven_3.play` (200 proven cards drawn at random) are the same for the readers of `research/writers-20.md`.
- `cl21_pairs_A.play` to `cl21_pairs_D.play` play two cards that meet in one mechanism, a pair for each line of `research/writers-21-pairs.tsv`; `research/writers-21-mechanisms.tsv` says which pairs of mechanisms a play holds. `cl21_pairs_mended.play`, `cl21_readings_mended.play` and `cl21_rulings.play` play the causes found, `cl21_readings_0.play` to `cl21_readings_2.play` what the readers of `research/writers-21.md` wrote down.
- `clp_inter_event.play`, `clp_inter_owner.play` and `clp_inter_bystander.play` (`crates/mtg-testkit/tests/plays/scripts`) play proven cards by class of what interferes: regeneration, Notion Thief, Solemnity and Rest in Peace; a stolen or exchanged permanent; a lifelinker beside creatures that deal damage together. A mended cause adds the other cards of its shape there.
- `clp_xcopy.play` (X, copies, free casts), `clp_seats.play` (three or four players, one of whom leaves), `clp_layers.play` (abilities and types taken away) and `clp_time.play` (extra, second and ended turns and combats) do the same for cards drawn at random from each class, `clp_popular.play` and `clp_mid.play` for the most played ones and for a draw among the 10,000 most played.
- `clp_own_words.rs` (`mtg-cards`) asks of every card whose text says "destroyed this way", "countered this way", "drew a card this way" or the like that its rules read just that. A card that reads it another way stands in its list and has a play.
- `clw_event.play`, `clw_owner.play`, `clw_bystander.play` and `clw_forms.play` play the next ones of each class, the most played first; `clw_same_cause.play` the cards that share a fault's cause, `clw_blind.play` forty drawn at random (`research/sample-6.md`), `clw2_blind.play` the faults a blind reading of newly proven cards found (`research/writers-15-blind.tsv`).
- `clw_happened.rs` (`mtg-testkit`) holds every game of the invariants to it: a name a step gives stands for an object that came to be, a step counts no more objects than moved, what a rule forbids does not happen, a death counts for who controlled the permanent, and who can't gain life gains none. The walks `happened` and `turned_over` put every card on a table where that matters.
- A new card whose text asks what happened gets a play with the thing in the way before it joins the corpus.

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
- `cargo test -p mtg-server --example dev_table` starts every named flow, and `E2E_DEAL=1 pnpm --dir web e2e e2e/dev-flows.spec.ts` plays each to its end in the browser.
- `cargo run -p mtg-protocol --example question_words -- lines` (or `-- triggers`, `-- options`, `-- games 6 330`) counts the lines, ordered triggers, options and questions that are not in the card's words ([ui-measure.md](ui-measure.md#what-a-question-says)).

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

## Costs

- Every crate but `mtg-core`, `mtg-import` and `mtg-db` depends on `mtg-cards`, so `affected` for a card or engine change selects nearly the whole workspace; a protocol change selects `mtg-protocol`, `mtg-stats`, `mtg-server` and the whole web check.
- A test process loads the built-in library once (`builtin::library()`) and reads the drafts once; `Library::with_drafts` admits them on every core. The `mtg-cards` integration tests load the fixture (about 11,000 Scryfall files) once per process (`tests/it/common/checks.rs`), hand each test a copy, and compile that corpus once per process on every core (`common::compiled`).
- Processor time on 4 cores: judging every corpus card in every walk 49 minutes, 53 s with the verdicts kept; every draft 11 minutes, 5 s with the verdicts kept. The longest part takes about 5 minutes of the clock beside other work, and a change of a writer costs an hour of processor time, shared by every core.
- A test build waits for `mtg-cards` (658 s, 559 of them code generation), beside it `mtg-engine` (610 s), then `mtg-testkit` (235 s) and the test binary of `mtg-cards` (167 s), all at three jobs on 4 cores; the unit tests of `mtg-cards` compile the crate once more. They need 12 GB of address space at four jobs and pass at two under `ulimit -v 12000000`. Clippy of the workspace takes 12 minutes of processor time. On 24 threads a change of `mtg-cards` builds and runs its tests in 630 s at level 3, 632 s at level 2 and 1,043 s at level 1 (every card judged), so it stays at 3.
- With the binaries in shards `affected` keeps every core busy: about 40 minutes of tests for the whole workspace on 24 cores, no process over 10 minutes, two thirds of it bot games (`Engine::apply`, mostly `priority_options`).

## Warm worktrees

`scripts/warm-target.sh` keeps a warm `target` per toolchain and commit in `~/.cache/mtg-cli/warm-target/<toolchain>-<commit>` (about 12 GB each; the newest `MTG_WARM_KEEP`, default 2, kept).

- `refresh [REF]` (orchestrator, after a green batch) runs the check's cargo calls on a clean copy of `main` and stores the `target`. The key digests `rustc -vV`, `rust-toolchain.toml`, `.cargo/config.toml`, `RUSTFLAGS` and the commit.
- `use` (first command of a new worktree) copies the entry closest to the checkout into `target` (reflinks, else read-only hardlinks for `.rlib`, `.rmeta` and `.so`, else a copy) and sets file times so cargo rebuilds only what changed. It refuses a non-empty `target` (`--replace` discards it) or a symlinked one.
- Cargo bakes the checkout's absolute path into several crates, so `refresh` and `run` work in a private namespace (`unshare -Urm`) where the checkout is bind-mounted at one fixed path. `run -- COMMAND...` runs a command there; `scripts/warm-bin/cargo` does it for a checkout with `target/.warm-target`, so `PATH=$PWD/scripts/warm-bin:$PATH` is all a warm worktree needs. Without namespaces `use` leaves `target` empty.
- A warm `target` serves the package selections it was built for (clippy of the workspace, the Postgres crates together, the other crates together); another selection rebuilds its dependencies. `MTG_WARM_BUILD` replaces the build command; `list` shows the entries.
