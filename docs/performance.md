# Performance

How load time, list speed, bot load and payments are measured, and the design rules that keep them fast.

## Client load

- Method: the live site and a local production build behind `deploy/nginx.conf`, in headless Chromium through the DevTools protocol, cold then warm cache; throttled runs use 60 ms latency and 10 Mbit/s. API calls are timed with `curl`.
- Bundles: `vite build` with source maps, sizes per chunk at gzip level 9; `web/src/bundleBudget.test.ts` holds the budgets.
- Rules: React and the router sit in a vendor chunk apart from the app code, so a release that changes app code only refetches the app chunks; nginx serves the build's precompressed `.gz` twins; the Latin font is preloaded; hashed assets are immutable for a year, the page `no-cache`.
- Pictures: the server fetches from the Scryfall CDN at most 8 at once, starts 25 ms apart, and a game's warm-up uses 4 of those slots, so a picture a player opens never queues behind it ([server.md](server.md), Pictures).

## Deck lists

How fast the deck choosers (lobby, Create game, Delves, the Decks page) get their lists.

- Method: `EXPLAIN (ANALYZE, BUFFERS)` of the list queries, and a local release server with an account of 24 Commander decks timed with `curl` right after start and warm.
- Rules: a card's default printing is one index probe; a precon list's card fingerprint reads only its own cards; precon judgements are kept in `precon_judgements` ([server.md](server.md), Precons), so a restart of the same build serves them at once and a release serves them marked `judging` while new ones are built; the client caches each list and reads it again behind the cached copy.

## Bot load

How bot thinking shares the server with requests, sockets and the database.

- Method: `cargo run --release -p mtg-server --example bot_load` plays three in-memory games of one passive person and three Very Hard bots, pinned to 8 cores for 90 s, and prints the latencies of the game browser's list, a static list and one game's page.
- Rules: every search stops at its deadline and frees its thinking slot ([bots.md](bots.md), Approach); thinking slots are half the cores and one per game ([server.md](server.md), Bot seats); lists read each table's published status within `STATUS_WAIT` (150 ms) instead of waiting on a slow write; a game whose person left closes after `MTG_BOTS_ALONE_SECS` however its bots play on.

## Bot games

How many CPU seconds the seeded bot games of `mtg-testkit` take; most of a game is the priority options (`priority::priority_options`), which the server works out for every decision too.

- Method: `cargo run -p mtg-testkit --example priority_digest [games] [family...]` plays seeded games of several deck families at two and four seats and prints a digest of every decision offered per family; a change that only speeds the engine up leaves every digest as it was. The CPU seconds of the `game` and `mechanics` test binaries are read with `/usr/bin/time`.
- Rules: the abilities of the battlefield that every card judged reads (the static abilities that name spells, the rules that let mana be spent as another type) are picked once per state and kept with the layers, also in a state with nothing to derive (`layers/picked.rs`); a card with no way to be cast from its zone is judged before anything a way would read (`ways::hindrance_noting`); the keywords given to a spell are read once per card; a price of mana alone reads no mana sources for the objects it takes; the Commander fuzz decks read each corpus card's color identity once per process (`commander_cards.rs`). The objects, histories and tallies of a state are shared with its clones until one side changes them (`shared_objects.rs`), so a face view or a hypothetical state copies only what it changes; a face view keeps its layers with its state's and drops them with them; while the options of a decision are worked out, the ways of each card, the mana abilities of each player, the spend traits of each object and the payment of each spell are read once per state of the scope (`faces::remembered`); a layers pass reads the statics outside the battlefield once, and the abilities a keyword adds are built once per thread.

## Paying on a crowded board

- Bounds: `crates/mtg-engine/src/mana_scale_tests.rs` (60 and 120 sources of every kind), `web/src/features/table/prompt/paymentScale.test.tsx` and `web/e2e/pay-crowd.spec.ts` (`?prompt=pay-crowd`, `pay-crowd-120`; the pay step opens in under 1 s at 2 and 4 seats, 1400 and 390 wide).
- Rules: permanents alike are one choice in every payment search; a payment stops growing once it has more parts than mana to use; the client tries the greedy payment first, caches its answers per decision, adds at most four sources that cost mana and gives the benefit of the doubt after 60 payments; the engine answers affordability from one-mana sources first and refuses at once a cost above everything the sources make.

## Game log commits

How long a move waits for its event append to be stored.

- Measurement: on the live database over 5 days, 537 `COMMIT`s of the log took over 1 s (mean 1.32 s, max 3.56 s). Only the commit is slow; the statements before it take milliseconds.
- Cause: a commit waits for the WAL flush, and the flush waits for the replicated volume (Longhorn).
- Rules: the append transaction of `PgEventStore` (also the take-back rewrite) runs `SET LOCAL synchronous_commit TO OFF` first, so its commit returns without the flush, in milliseconds. No server-wide or pod setting changes, and accounts, seats, games and decks keep the default.
- Trade-off: a database crash can lose the last ~0.5 s of acknowledged moves (the WAL writer flushes within that); the log stays consistent.
- Bound: `crates/mtg-server/tests/it/pg_store.rs` reads the commit mode inside the write through a trigger and checks that a plain write on the same connection still has `on`.
