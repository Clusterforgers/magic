# Plan

Goals, architecture and principles of the platform; progress is in [ROADMAP.md](ROADMAP.md).

## Goals

- Browser-hosted Magic: The Gathering for friends on a Rust backend, a TypeScript client and Postgres, deployed to a k3s cluster.
- Precon decks and own decks; Normal, Commander and team formats; any number of players.
- Arena-style guided play: legal plays highlighted, an explicit pass, nothing to guess.
- Every card plays automatically; by-hand play is the fallback for text the engine does not run.

## Architecture

A Cargo workspace; each crate has one responsibility and the engine does no IO.

| Crate | Responsibility |
|---|---|
| `mtg-core` | Ids, mana, colors, characteristics, shared value types |
| `mtg-engine` | Deterministic rules engine ([engine.md](engine.md)) |
| `mtg-cards` | Card DSL, card definitions, oracle-text compiler, support states ([cards-dsl.md](cards-dsl.md)) |
| `mtg-import` | Scryfall and MTGJSON import, deck-list parsers and exporters ([data-sources.md](data-sources.md)) |
| `mtg-db` | Postgres schema and repositories |
| `mtg-cli` | Fetch and ingest card data, compile, coverage, the Forge translator |
| `mtg-protocol` | Wire messages and per-seat views; TypeScript bindings via ts-rs ([protocol.md](protocol.md)) |
| `mtg-server` | axum REST and WebSocket, accounts, lobbies, game actors, persistence ([server.md](server.md)) |
| `mtg-campaign` | Delves, the co-op boss rush; no IO ([delves.md](delves.md)) |
| `mtg-stats` | Player statistics from finished games; no IO ([player-stats.md](player-stats.md)) |
| `mtg-testkit` | Scenarios, synthetic cards, invariants, bots ([testing.md](testing.md), [bots.md](bots.md)) |
| `mtg-features` | No code: one set of library features for every build |
| `web/` | React client: Vite, Tailwind + shadcn/ui, TanStack Router, zustand, dnd-kit, Motion ([web.md](web.md)) |

## Principles

- The engine runs until a player must decide and publishes a `Decision` with every legal option; the UI offers exactly those.
- Game state is the fold of an event log under a seeded RNG: replay, reconnect, persistence and reproducible failures come from that.
- Characteristics derive from base values plus continuous effects (layers, CR 613); keywords live once in the engine.
- Formats implement the `FormatRules` trait and share the engine.
- Cards are JSON rules in the DSL; support is computed from the rules and the engine's capabilities.
- Card data comes from Scryfall bulk files and MTGJSON precons, never per-card scraping; tests cite rules by number (`CR 702.7`).
- Each game lives in an in-memory actor with its event log persisted, so the single replica restarts and resumes; no scale-out.
- Private, non-commercial use among friends under Wizards' Fan Content Policy; card art stays attributed.
- CI runs when a release is published; `scripts/check.sh` gates every merge.
