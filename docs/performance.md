# Performance

How load time, list speed, precon views, bot load, payments, the checker's judging and the memory of the card jobs are measured, where the time goes (Profile), and the design rules that keep them fast and small.

## Client load

- Method: the live site and a local production build behind `deploy/nginx.conf`, in headless Chromium through the DevTools protocol, cold then warm cache; throttled runs use 60 ms latency and 10 Mbit/s. API calls are timed with `curl`.
- Bundles: `vite build` with source maps, sizes per chunk at gzip level 9; `web/src/bundleBudget.test.ts` holds the budgets.
- Rules: React and the router sit in a vendor chunk apart from the app code, so a release that changes app code only refetches the app chunks; nginx serves the build's precompressed `.gz` twins; the Latin font is preloaded; hashed assets are immutable for a year, the page `no-cache`.
- Pictures: the server fetches from the Scryfall CDN at most 8 at once, starts 25 ms apart, and a game's warm-up uses 4 of those slots, so a picture a player opens never queues behind it ([server.md](server.md), Pictures).

## Deck lists

How fast the deck choosers (lobby, Create game, Delves, the Decks page) get their lists.

- Method: `EXPLAIN (ANALYZE, BUFFERS)` of the list queries, and a local release server with an account of 24 Commander decks timed with `curl` right after start and warm.
- Rules: a card's default printing is one index probe; a precon list's card fingerprint reads only its own cards; precon judgements are kept in `precon_judgements` ([server.md](server.md), Precons), so a restart of the same build serves them at once and a release serves them marked `judging` while new ones are built; the client caches each list and reads it again behind the cached copy.

## Precon views

How long a precon's cards take to open (`GET /api/precons/{code}`) after a start, after new card data, again and after a pause: a page's first build decides each card the library holds no decision on, and a decision reads the card's draft back through every writer.

- Method: a release server on a copy of the local database; for three BLC precons the first request after 15 s idle (past the blocking pool's 10 s keep-alive) and two repeats, then the same again; with tokio's default workers and with 72 (the live node's cores); with the index built at the start, with the judgements kept from the start before (no card decided) and right after one compiled row is written again (every decision dropped, the index judged again); every precon's page once and again, compared byte for byte with pages judged anew. `perf stat -e instructions:u` of one ability's writers.
- Measurement: a kept page answers in 0.02–0.09 s (2 of 75 answers at 0.17 and 0.32 s), after a pause as fast as again, with 24 workers or 72 (load 18–50); its build takes 0.04–0.44 s while the library holds the decisions, 0.5–1.2 s after a start with kept judgements and 1.1–6.2 s right after a compiled row is written (load 18–50). Judged anew on every request, a page took 0.03–0.26 s while the decisions were held, also after a pause (single answers to 4.7 s), and 0.56–0.72 s on every request while the index was judged again, since each waited `FRESH_WAIT` for it (load 20–70). The 199 pages hold 19.7 MB of JSON. The static of Animated Army's Bello, Bard of the Brambles writes in 6.8 G instructions, 248 whole writes and 248 abilities written (60 G, 6,111 and 1,531 with no wordings kept).
- Rules: a card's verdict reads its draft back once (the library keeps the clauses that differ with the card's decision), the pairer writes each ability once, and while one write lasts the writers keep each ability's whole wordings by form (`written_memo::whole`), so the writers that rewrite a selector into another form and write that (ef1, bl1) run every writer once per form, not once per path to it. A precon's page is built once per stamp of the index and kept as its JSON for the whole process (`precons/pages.rs`), so a repeat or a request after a pause judges and words nothing on whatever thread serves it, and requests at once share one build; a page takes its code from the held index of the same precons instead of waiting `FRESH_WAIT` for the index to be judged again.
- Writers: a list of wordings takes new ones by look-up (`compile/read/distinct.rs`), and a writer that adds at most a few stops wording at the last one it adds; the readers' words and the JSON of an ability are kept while a write lasts (`written_memo::plain`, `ability_json.rs`); shapes a writer compares with are built once per process. The steps of an `If` are written between two markers (`w4a_if.rs`): past the first 4,096 wordings, such a twin keeps one wording of each ending, since only the words between the markers are taken. Dropping repeats earlier changes which wordings a writer that counts from the front takes, so a change here is held against the fingerprints of `words_cost` (Profile).
- Words at the table: `rules_words` and `table_words` stop at `MOST_WORK` (`written_memo::bounded`), counted by the bytes of each ability written anew and the wordings walked, so every machine words the same abilities; an ability past it shows its printed line.
- Bound: `crates/mtg-cards/src/compile/read/tests/written_memo_bounds.rs` holds the abilities that take longest (Birthing Ritual 1,000 abilities written, Saruman of Many Colors 800, Spinal Embrace 60 and 720,000 wordings) and Bello's static under 400 whole writes and 400 abilities written, and the wordings kept equal to those written anew, also for triggers whose event the event writer words after stand-ins. `crates/mtg-server/src/precons/page_tests.rs` holds one build per page and stamp, also for a request on a thread that never served one, equal to a page built anew, and a new build after a verdict, a compiled row or a precon.

## Bot load

How bot thinking shares the server with requests, sockets and the database.

- Method: `cargo run --release -p mtg-server --example bot_load` plays three in-memory games of one passive person and three Very Hard bots, pinned to 8 cores for 90 s, and prints the latencies of the game browser's list, a static list and one game's page.
- Rules: every search stops at its deadline and frees its thinking slot ([bots.md](bots.md), Approach); thinking slots are half the cores and one per game ([server.md](server.md), Bot seats); lists read each table's published status within `STATUS_WAIT` (150 ms) instead of waiting on a slow write; a game whose person left closes after `MTG_BOTS_ALONE_SECS` however its bots play on.

## Bot games

How many CPU seconds the seeded bot games of `mtg-testkit` take; most of a game is the priority options (`priority::priority_options`), which the server works out for every decision too.

- Method: `cargo run -p mtg-testkit --example priority_digest [games] [family...]` plays seeded games of several deck families at two and four seats, among them those whose cards trigger and replace from other zones than the battlefield, and prints a digest of every decision offered, answer given and event that followed per family; a change that only speeds the engine up leaves every digest as it was, as it leaves the event digest of `action_cost --digest`. The CPU seconds of the `game` and `mechanics` test binaries are read with `/usr/bin/time`.
- Rules: the abilities of the battlefield that every card judged reads (the static abilities that name spells, the rules that let mana be spent as another type) are picked once per state and kept with the layers, also in a state with nothing to derive (`layers/picked.rs`); a card with no way to be cast from its zone is judged before anything a way would read (`ways::hindrance_noting`); the keywords given to a spell are read once per card; a price of mana alone reads no mana sources for the objects it takes; the Commander fuzz decks read each corpus card's color identity once per process (`commander_cards.rs`). The objects, histories and tallies of a state are shared with its clones until one side changes them (`shared_objects.rs`), so a face view or a hypothetical state copies only what it changes; a face view keeps its layers with its state's and drops them with them; while the options of a decision are worked out, the ways of each card, the mana abilities of each player, the spend traits of each object and the payment of each spell are read once per state of the scope (`faces::remembered`); a layers pass reads the statics outside the battlefield once, and the abilities a keyword adds are built once per thread.
- Reading less: an object takes the facts of its card as it is made (`card_facts.rs`: an ability that works outside the battlefield, a characteristic-defining one, on any face or added by a keyword), so replacement gathering, trigger detection and state triggers read only the objects whose abilities may work where they are (every permanent; a card elsewhere whose facts say so, one that is face down, a permanent's or cast another way, or one the layers hold), listed once per state and dropped with the layers (`GameState::working_objects`), and a card outside the battlefield with no characteristic-defining ability is its printed characteristics. A permanent's abilities are read where the layers keep them, not collected; a static ability that copies nothing reads no condition for the copy pass (CR 707); the departures scan nothing while every seat plays; a commander's color identity is read once as the game is set up, and an ability's serialized form is compared with the two-pairs mana once per process; the keyword table and the loop counts hash with the fast hash of the state fingerprints, while a loop's shape keeps SipHash, since the log holds it.
- Bound: `crates/mtg-testkit/tests/cost/main.rs` counts with dhat the allocations of the first 600 answers of a seeded four-seat bot game as the engine applies them: at most 147 an answer and 145 a priority pass on average (now 128 and 125). The seats play the fixed synthetic trigger, spell, keyword and plain decks of `mtg-testkit` (`decks.rs`), built from the seed alone, so only an engine change moves the count, never a new corpus card.

## Paying on a crowded board

- Bounds: `crates/mtg-engine/src/mana_scale_tests.rs` (60 and 120 sources of every kind), `web/src/features/table/prompt/paymentScale.test.tsx` and `web/e2e/pay-crowd.spec.ts` (`?prompt=pay-crowd`, `pay-crowd-120`; the pay step opens in under 1 s at 2 and 4 seats, 1400 and 390 wide).
- Rules: permanents alike are one choice in every payment search; a payment stops growing once it has more parts than mana to use; the client tries the greedy payment first, caches its answers per decision, adds at most four sources that cost mana and gives the benefit of the doubt after 60 payments; the engine answers affordability from one-mana sources first and refuses at once a cost above everything the sources make.

## Crowded boards

What a game costs on boards past anything a table reaches by hand (`mtg_testkit::stress`): counts of the whole board on every permanent, a sweep of hundreds of tokens under sixteen Coats of Arms, hundreds of triggers at once, a stack of sixty questions, copies of copies, an Aura on every creature.

- Method: `cargo run --release -p mtg-protocol --example stress_table all 200 20` plays 20 answers with 4 seats of 200 permanents each and prints the mean and the slowest of every stage; batches are those of all four seats and a spectator. `BOTS=6` adds a Very Hard bot told to stop after 0.5 s.
- Measurement (4 cores, half of them busy; mean and slowest answer, slowest batches, catch-up of a seat that joins, at 200 permanents a seat): mixed 92 and 285 ms, 404 ms, 1.4 s; tokens 186 ms and 3.5 s (the sweep), 3.4 s, 3.0 s; triggers 69 ms and 1.1 s (30,605 events), 228 ms, 247 ms; stack 1 and 2 ms, 24 ms, 52 ms; copies 59 and 212 ms, 241 ms, 1.6 s; Auras 13 and 63 ms, 220 ms, 195 ms. The view of one seat takes at most 52 ms. Memory peaks at 430 MB, 890 MB with the 30,605 events. At 400 a seat the mixed board takes 476 ms and 1.5 s, 1.1 s and 4.3 s. A Very Hard bot stops at most 1.6 s after its time.
- Rules: a pass over the layers keeps the counts it makes and the sets its effects apply to until an effect writes what they read; what is worked out of one state is kept for all viewers of a batch; a tax and a chapter ability are looked up at the permanents that have them; the stack forecast gives up past `MAX_WORK` ([engine.md](engine.md), Continuous effects, Stack forecast).
- Limits: a sweep works the layers out once for each death, so 680 deaths under sixteen Coats of Arms take several seconds; one action that sets off 30,000 events makes a message of 18 MB. The server gives a game's work up at its limit ([server.md](server.md), Game work) and the state before the action holds.
- Bound: `crates/mtg-protocol/tests/it/crowded_boards.rs` holds every stage on all six boards under a third of that limit in a debug build and restores each game; `crates/mtg-engine/src/layers/crowd.rs` holds the kept counts and sets equal to those made afresh.

## Game log commits

How long a move waits for its event append to be stored.

- Measurement: on the live database over 5 days, 537 `COMMIT`s of the log took over 1 s (mean 1.32 s, max 3.56 s). Only the commit is slow; the statements before it take milliseconds.
- Cause: a commit waits for the WAL flush, and the flush waits for the replicated volume (Longhorn).
- Rules: the append transaction of `PgEventStore` (also the take-back rewrite) runs `SET LOCAL synchronous_commit TO OFF` first, so its commit returns without the flush, in milliseconds. No server-wide or pod setting changes, and accounts, seats, games and decks keep the default.
- Trade-off: a database crash can lose the last ~0.5 s of acknowledged moves (the WAL writer flushes within that); the log stays consistent.
- Bound: `crates/mtg-server/tests/it/pg_store.rs` reads the commit mode inside the write through a trigger and checks that a plain write on the same connection still has `on`.

## Move views

What a move's views cost (every viewer's view of the state before and after the move, `project_events`) and what its passes for seats read to decide (`Running::skip_idle`).

- Measurement: `move_load` with `GAMES=1 MOVES=200 WORKERS=1` (147 moves): 17.9 M instructions a move (`perf stat`, less a `MOVES=0` run); callgrind gives the answer 1.4 M, the passes for seats 4.6 M (6.7 passes a move, all of it their engine steps) and the views 10.8 M, with 230 calls of `wording::activated_views` and 0.21 renders of an ability's words a move.
- Rules: the words of an ability depend on the ability alone, so the views word each ability once per thread (`wording_memo.rs`, by value, at most 4,096 kept): a move words only the abilities no earlier view on its thread showed, where wording them anew for each view took 72 renders and 271 M instructions a move. The stack forecast is worked out once per state (`forecast_cache.rs`). A pass reads only what it decides on: the key of the ability on top of the stack (`AutoYield::of`) and the name of a trigger's source (`ObjectView::name_of`) are read off the object as a spectator's view shows them (its name, its source and its words, which the views keep), without building that view, and only for a seat that holds a yield or a rule; a decision's automatic answer is worked out once for its verdict and its pass. Building the spectator's whole view instead takes 6.6 M instructions a key and works out forecasts no view shows (50 a run instead of 1).
- Bound: `crates/mtg-protocol/tests/it/view_wordings.rs` plays seeded four-seat Commander bot games: the batch of every move and every viewer's whole view after it are byte-identical with the words kept and worded afresh; the opening words at most 40 abilities, a later move at most 12 and the later moves at most 0.5 a move. `crates/mtg-protocol/tests/it/pass_reads.rs` checks every key and name of seeded games of Commander decks, triggered abilities and face-down creatures against the whole views and counts no view or forecast built for them (`object_views_built`), and `crates/mtg-server/src/running/pass_reads.rs` plays seeded games through the passes while every seat yields and holds rules: they build no object view and work out no forecast.


## Judging

What judging every card costs (`coverage --all`, `analyze_with`): each card is compiled, and compiled rules are read back against the printed text (`proposal::differing`) as the server decides them.

- Measurement: the `mtg-cli` example `checker_cost --only judge` under `perf stat`, less a `--setup` run of the same build (8 G); callgrind on one card in 100 (`--every 100`). The 32,643 Commander cards of the Oracle Cards download take 0.72 T instructions and 93 s (load 30–59), and 6.60 T and 1,267 s (load 29–89) without the rules below; the writers take 80% of it, and 15,205 of the 31,054 compiled abilities equal one written before (21% of the writers' time).
- Cause: the readers compare a clause with every wording of their tables (about 940 comparisons a clause), so normalizing both texts of each comparison afresh (`same_text`, `same_written_text`) is 80% of judging, and of compiling; reading a card back compiles it again, and the pairer's shared sentences write both abilities again.
- Rules: a text's normal form is kept per thread for each way of comparing (`tokens/forms.rs`, at most 4,096 texts each, emptied when full); `compile` keeps its last card per thread, so the read-back reuses the clauses the judgment compiled; a rules file that plays is judged without compiling its card; the pairer's shared sentences take the wordings it keeps (Precon views); the predefined tokens load once per run.
- Bound: `scripts/judge-diff.sh [BASE] [--every N]` builds `checker_cost` at the base and in the working tree, the base in a target directory of its own, judges every card with both and compares, card by card, the rules source, state, blockers and rules digest and the read-back verdict and wording of every clause; run it after a change to the comparisons, the pairing or the judge.

## Card memory

What the card jobs hold at their peak: the post-release Job runs `compile --all` and `coverage --all --snapshot` under a 2 GiB limit, the daily `refresh` runs under 4 GiB (`docs/deploy.md`).

- Measurement: `scripts/card-memory.sh [--refresh]` fills a scratch database from the cache and prints the peak resident memory of each job (GNU time); it fails when one is over `MTG_MEMORY_LIMIT_MIB` (1,024). On the full card set (32,654 Commander cards, 17,289 compiled rows, 6,624 drafts, 24 cores): `compile --all` 459 MiB, `coverage --all --snapshot` 437 MiB, `refresh --force` with every row stale 532 MiB.
- Cause: reading a draft back (its writers' wordings) holds up to 120 MiB at once (Nylea's Presence). A drafts check that reads every draft back on every core and on a copy of the library, only to learn whether the draft loads, peaks at 719 MiB on 4 threads and about 1 GiB on 24 to 96; `compile --all` with it peaks at 1,130 MiB.
- Rules: the drafts check decides whether a draft loads from its rules and proof alone, which is all that decides it (`Library::drafts_left_out`, one row at a time, no copy of the library); it then peaks at 514 MiB on 4 threads and 521 MiB on 24, so the cores of a node barely count. `compile` writes each batch of 500 rows once it is full and never holds every compiled row. Each card job stays under 1 GiB.
- Bound: `scripts/card-memory.sh` after a change to the compiler, the drafts or the writers; `partial_draft` checks that the rows left out without the library are those `with_drafts` leaves out, whatever they read back as, and `compile::rows_written_in_small_batches_are_the_rows_written_at_once` the batches.

## Game work

What handing each move to the game pool costs ([server.md](server.md), Game work).

- Measurement: `move_load` with `GAMES=2 MOVES=400` (560 moves, 4 seats, `profiling` build, 4 cores, load 1 to 1.5), three runs each, alternating. Median move with the pool 9.8, 8.5 and 8.4 ms, on the runtime's workers 9.4, 9.1 and 8.7 ms; engine 1.5 to 1.7 ms against 1.6 to 1.7 ms, views 4.1 to 4.7 ms against 4.4 to 4.8 ms. The difference is below the noise.
- Rules: the engine's state is copy-on-write and the kept copy leaves the log out (`Engine::without_log`), so the length of the game does not enter its cost.

## Profile

Where the time goes, ranked. Each number names its command; a wall time carries the load (`uptime`, 24 cores) it ran under.

- Method: instruction counts (`perf stat -e instructions:u`, less a `--setup` run that only loads the cards and builds the decks), allocation counts (dhat) and call counts, which hold under load; callgrind gives the share of each function. The examples build as release code with line tables: `cargo build --profile profiling -p <crate> --example <name>`.
- Engine: `scripts/profile.sh engine [games] [seats] [seed]` prints the instructions per answer of the `mtg-testkit` example `action_cost` (seeded Commander bot games; its `--invariants` adds the checks of the test games, 28% more instructions); the example `action_allocs` prints allocations per answer and their sites. Shares: `valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*play_game_with_bots*' target/profiling/examples/action_cost 1 4 0`, then `scripts/profile.sh top <file>` and `calls <file> <regex>`.
- Server: the game actor times the stages of each move (engine, views, append, records, announce) and logs them at debug under `mtg_server::moves`; a move over `SLOW_MOVE` (250 ms) is a `slow move` warning (`crates/mtg-server/tests/it/slow_moves.rs`). The `mtg-server` example `move_load` (`GAMES`, `MOVES`, `WORKERS`) plays four-seat bot games through the actors on the local Postgres and prints each stage's mean, p50, p95 and share, and the serialisation per message.
- Checker: the `mtg-cli` example `checker_cost` compiles every Commander-legal card of the Oracle Cards download, judges them all and times every ability's writers (`written_variants`); `--only compile|judge|write` runs one phase, `--every N` takes a slice for callgrind, `--setup` only loads the cards and `--dump FILE` writes every verdict (`scripts/judge-diff.sh`).
- Writers: the `mtg-cards` example `words_cost OUT.tsv [--limit SECONDS] [--jobs N] [--only SLUG,SLUG]` times every ability of the corpus and the drafts in worker processes and prints per ability the wordings, the distinct ones and a hash of them sorted and in order; two outputs with equal hashes word every card alike. The 25,897 abilities take 10 minutes of CPU, 3 over ten seconds each (Spinal Embrace 31 s, Reno and Rude 19 s, Jor Kadeen 12 s) and 74 over one.
- Web: `MTG_PROFILE=1 pnpm exec vitest run src/features/table/updateProfile.test.tsx` prints the commits, rendered and whole-tree milliseconds and CPU milliseconds of each kind of game update at 4 and 12 seats of 40 permanents (a tap, a step and an answer commit the table once, a decision twice: its words come in a deferred commit; no update sets off a nested one); `pnpm build` gives the chunk sizes `bundleBudget.test.ts` holds.
- Tests: `scripts/profile.sh tests` ranks the binaries of the last gate and full runs and the slowest tests on record (`~/.cache/mtg-check`), slow-list entries marked; `cargo test --workspace --no-run --timings` times each compile unit.

| # | Finding | Measure | Command | Line |
| --- | --- | --- | --- | --- |
| 1 | Three fifths of a move is its views (Move views), a quarter the engine steps of its passes for seats | 17.9 M instructions a move: the answer 1.4 M, the passes for seats 4.6 M (6.7 passes a move at 0.69 M, all of it engine steps: the next seat's priority options 0.27 M, state-based actions 0.13 M, trigger detection 0.09 M, layers 0.09 M, replacement gathering 0.04 M; object lookups by id 0.11 M among them), the views 10.8 M | `move_load`: `perf stat` with `GAMES=1 MOVES=200 WORKERS=1` less `MOVES=0`, callgrind of the same, `--toggle-collect='*skip_idle*'` for the passes alone | — |
| 2 | An engine answer is mostly the priority options and the layers | 1.88 M instructions and 883 allocations (150 KB) per answer; priority options 32%, layers 29% (the conditions of static abilities 8%, which count objects by their whole characteristics), trigger detection 15%, state-based actions 14%, object lookups by id 8%; most allocations are those conditions' (85 an answer), the characteristics a read clones (53) and the layers' records (50); a face view works out its own layers (1.1%) | `scripts/profile.sh engine 4 4 0`; callgrind; `action_allocs 1 4 0` | pf1l |
| 3 | The drafts checker test takes minutes | it judges every draft in 198 s and 780 CPU-s on 4 cores; writing the 5,966 drafts' abilities once each takes 319 CPU-s, of which 38 drafts over a second take 94 s; it is on the slow list | `--report-time` on the `mtg-cli` `it` binary; `words_cost`; `scripts/profile.sh tests 20` | pf1o, pf1p, ts1p |
| 4 | The opt-level 3 crates' unit tests are the largest build units | a cold `--no-run` build: 3,046 unit-seconds in our crates, 24.4 T instructions, 4,358 CPU-s (609 s wall at 8 jobs, load 11–24); `mtg-cards` unit tests 535 s, `mtg-engine`'s 331 s, `mtg-cards` `it` 247 s; `mtg-testkit` and `mtg-protocol` build at level 1 | `cargo test --workspace --no-run --timings` | — |
| 5 | Live log writes stall | 64 statements of 1.0–2.2 s (59 `COMMIT`, 5 `INSERT INTO game_events`; mean 1.35 s) in two four-seat games under synchronous commit | the live server log | pf1c |
| 6 | The writers take most of a checker run | 32,643 cards: compile 97 s (16,118 generated), judging 115 s, writers 120 s for 31,054 abilities (3.9 ms and 15.9 wordings each); 1.56 T instructions, judging 0.72 T of them and the writers 80% of judging (load 29–53) | `checker_cost` | pf1p, pf3 |

The checker's costliest abilities by writer time (`checker_cost`, load 42–58); the top 20 are 8.2% of all writer time, and each ability of the hybrid Aura cycle (Scourge of the Nobilis and kin) has 3,521 wordings:

| Card, ability (from 0) | ms | Wordings | Card, ability (from 0) | ms | Wordings |
| --- | --- | --- | --- | --- | --- |
| Slimy Piper 0 | 1,301 | 34,150 | Bold Defense 1 | 434 | 3,936 |
| The Sword of Kahless 0 | 959 | 2,238 | Orthion, Hero of Lavabrink 0 | 428 | 2,726 |
| Brenard, Ginger Sculptor 1 | 750 | 623 | Let's Play a Game 0 | 381 | 8,856 |
| Sanctum of Calm Waters 0 | 647 | 228 | Scourge of the Nobilis 1 | 363 | 2,224 |
| Draconic Intervention 1 | 625 | 15,120 | Blood-Chin Fanatic 0 | 322 | 1,224 |
| Gray and Adira, Forever Joined 0 | 578 | 9,672 | Cabaretti Courtyard 0 | 319 | 5,371 |
| Restoration Magic 0 | 535 | 11,171 | Helm of the Ghastlord 2 | 312 | 2,406 |
| Ghastly Death Tyrant 0 | 525 | 6,666 | Molten Echoes 1 | 285 | 1,792 |
| Rite of Consumption 1 | 474 | 4,970 | Dominion Infiltration 0 | 280 | 1,915 |
| You Meet in a Tavern 0 | 439 | 7,932 | Projektor Inspector 0 | 280 | 79 |
