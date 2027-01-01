# Data sources

External data the project reads (Scryfall, MTGJSON, deck exports, Forge scripts) and how `mtg-cli` fetches and loads it.

## Bulk data

- **Scryfall** (`GET https://api.scryfall.com/bulk-data`): gzipped JSONL (`jsonl_download_uri`). `oracle_cards` is the catalogue, `rulings` the rulings, `default_cards` every printing (English, else the printed language). `mtg_import::scryfall::{cards_jsonl, rulings_jsonl}` parse them; `cards` and `rulings` read older JSON-array dumps.
- **MTGJSON**: `https://mtgjson.com/api/v5/DeckList.json` indexes decks by type; a deck is `.../decks/<fileName>.json`.
- Quirks: MTGJSON names reversible cards `A // A` (Scryfall `A`), and memorabilia `front_card` placeholders share names with real cards but are not deck cards.

## mtg-cli

`DATABASE_URL` selects the database (`.cargo/config.toml` defaults to the local one); `--cache <dir>` or `MTG_CACHE_DIR` the cache (default `$XDG_CACHE_HOME/mtg-cli` or `~/.cache/mtg-cli`). Progress goes to stderr, one summary line to stdout; `--help` lists every subcommand.

```sh
docker compose up -d db
cargo run -p mtg-cli -- fetch scryfall               # Oracle Cards and rulings
cargo run -p mtg-cli -- fetch scryfall --printings   # and Default Cards, every printing
cargo run -p mtg-cli -- fetch decks                  # the Commander precons
cargo run -p mtg-cli -- ingest                       # migrates, then loads the cache
cargo run -p mtg-cli -- compile --all                # stores the compiled rules as card_rules rows
cargo run -p mtg-cli -- status                       # cache, row counts, latest import runs
```

- **`fetch scryfall`** downloads `oracle_cards` and `rulings` (and `default_cards` with `--printings`), skipping a file the manifest holds under the listing's `updated_at` (`--force` overrides). Downloads go to `<name>.part`, resume with `Range`, are checked (gzip, `compressed_size`), hashed (SHA-256) and renamed; `manifest.json` records each file.
- **`fetch decks`** saves `DeckList.json` and its decks (default type `Commander Deck`; `--type` repeatable or `all`; `--only <NAME>`; `--limit <N>` newest). A cached deck is re-asked only when the index build changed, with `If-None-Match`. A missing deck is skipped; any other failure stops the run.
- **Politeness**: `User-Agent: mtg-cli/<version>` and `Accept` on every request, at least 100 ms apart (`MIN_GAP`). After a connection failure, a timeout, 408, 425, 429 or 5xx a request is tried again, three tries in all (waits of 2 s and 4 s, or `Retry-After` up to 60 s).
- **`ingest`** streams the cache through `mtg-import` and upserts in batches (`--batch-size`). Each run stores the SHA-256 of its input in `import_runs.input`; an unchanged input skips the source (`--force` reloads). Printings, rulings and decks include the cards input in their identity.
  - `card_ranks` takes the EDHREC rank of every ranked card (read queues order by it), refreshed when cards were imported or none is stored.
  - Default Cards is its own import (`scryfall_printings`) after the cards: printings only; a printing of an unknown card counts as orphaned. Reversible cards add a printing to the card of their faces.
  - `printings.flavor_name` and `printed_name` hold any language's names; `cards.melds_into` the meld result's name (a change counts as an update for `CardRepo::index_version`).
  - A failed run keeps finished batches; a record Postgres cannot store is skipped and counted; a run `running` for over an hour is marked failed at the next start. `--dry-run` checks the files without a database. `migrate` only applies migrations.
- **`compile`** compiles stored deck cards (precon cards by default, `--all`, or `--card <name>`) into `card_rules` rows ([cards-dsl.md](cards-dsl.md)). A row with the same printed-data fingerprint and compiler version is kept. A card read as nothing, one that fails a check and one a hand-written file covers have no row. Rows of cards no longer stored are removed. It also stores the build's embedded drafts in `card_drafts` and retires stale ones.
- **`coverage`** judges stored precon cards (`--deck`) by the server's decision (`Library::support` over the compiled rules; text that reads back differently is `Manual` with `rules: readback:Differs`) and ranks blockers (`--top`). `--all` takes every Commander-legal card and adds the Verified share among the most played; `--out <file>` writes the unverified among the first 2,000 (`SWEEP_CARDS`). A card weighs `1 / (rank + 100)`.
  - `--all --snapshot` stores a coverage snapshot for the Card support page ([server.md](server.md), Card support). `--release <tag>` (or `MTG_RELEASE`) names the release; a snapshot equal to the newest is not stored.
- **`refresh`** is the daily job: conditional fetches, then `ingest`, `compile --all` and `coverage --all --snapshot`. It loads nothing when no upstream file changed since the last successful run of the same release (`--force` loads anyway). While a game is `running` it loads nothing and records the run as deferred (`--even-if-games`), since a rules change after a restart fails a stored game. Each run is a `card_refresh_runs` row.
- **`fix-marks`** lists cards marked important to fix (`--limit`; [server.md](server.md), Fix marks). **`reads`** lists read verdicts (`--wrong`; `--quick` keeps verdicts an account gave less than 4 s apart). **`draft-suspects`** ranks drafts by how far the engine's English differs from Oracle text (no database).
- **`export-precon --code C --name N [--swap 'Old=New']...`** writes a stored precon as a `mtg-campaign` deck (`content/decks/<code>-<slug>.json`: commander shuffled into one list, each swap turning every copy of a by-hand card into a basic of the deck's colors). The Delves boss decks are these files; their content test holds each to 100 automatic cards.

Real-data tests are ignored by default: `MTG_REAL_DATA_DIR=<dir> cargo test -p mtg-import real_data:: -- --ignored`, where the directory holds the downloads or is the cache itself.

Corpus records in `mtg-cards/tests/fixtures/corpus/` are copies of Oracle Cards records, never typed by hand; `cargo test -p mtg-cards fixture_real::` compares each with the cache (`MTG_CACHE_DIR` names another) and `MTG_UPDATE_FIXTURES=1` rewrites those that differ ([cards-dsl.md](cards-dsl.md), a newer download). `mtg_testkit::corpus::scryfall_array` joins them into one array.

## Tokens and pictures

- Tokens are Oracle Cards records (layouts `token`, `double_faced_token`), stored with `is_deck_card` false. Nothing links a token to its makers, so the server finds one by name and facts ([server.md](server.md), Pictures).
- `image_uris` (per face for multi-face cards) hold `small`, `normal`, `large`, `png`, `art_crop` and `border_crop` links on `cards.scryfall.io`, with a query that changes when the picture does.

## Mana cost strings

- `mana_cost` is per face; split and adventure cards join faces as `{2}{B} // {B}` (`ManaCost::parse_faces`); transform and modal cards fall back to the front face (`CardRecord.mana_cost`).
- `ManaCost` sorts symbols. `ManaCost::parse` reads whole numbers, the five colors, `{C}`, snow `{S}`, and every hybrid and Phyrexian symbol; it refuses `{X}`, `{Y}`, `{Z}`, `{HW}`, `{D}`, `{L}` as `Unsupported`.
- `CardFace::cost()` turns the text into a cost: `None` for no cost, `Some` otherwise (`{0}` included), or an error naming the symbol.
- `tests/fixtures/scryfall_mana_costs.tsv` holds every distinct cost with Scryfall's `cmc` and colors; `tests/it/mana_costs.rs` checks parses against it.

## Deck export formats

- **Moxfield** (`Moxfield`): `N Name (SET) num *F*|*E* #tag`, blank line, `SIDEBOARD:`, then `STICKERS:`. Commanders are the unmarked first lines and stay in Main for `parse`. `#tag` is dropped. Multi-face is `A / B`. Detected by `*F*`/`*E*` or an all-caps header with printings.
- **Archidekt** (`Archidekt`): `Nx Name (set) num *F*|*E* [Category{flags},...] ^Label,#color^`. **The first category decides the board**: `{top}` is the command zone, `Sideboard` the sideboard, another `{noDeck}` the maybeboard, else main. A lone non-entry line above a block is a header, never an error; without brackets the role headers decide.
- **Arena** (`Arena`): an `About`/`Name` preamble, `Commander`, `Deck`, `Sideboard` headers, no printings; split cards `A /// B`. Lossy (non-Arena cards dropped); tests require a subset.
- **MTGO text** (`MtgoText`, not `.dek`): `N Name`, `SIDEBOARD:`, then a headerless trailing block that **is the command zone** with or without a sideboard. Split cards `A/B`. Plain text reads that block as the sideboard.
- Collector numbers are free text (`1492★`, `NPH-123`); set codes may start with a digit or have five characters. `_____ Goblin` is a card.
- `Attractions:`, `Contraptions:` and `Stickers:` are sections of their own (`Section::Attractions`, `Contraptions`, `Stickers`).
- Fixtures: `tests/fixtures/real/<site>/` are verbatim exports (never reformat); `fixtures/corpus/` holds public decks with a provenance README. `tests/it/real_exports.rs`, `corpus_*.rs`, `resolve_corpus.rs` and `resolve_names.rs` pin detection, sections, round trips and resolution; `mtg-db`'s `card_index_names.rs` requires the stored and built indexes to agree.

## Writers

`decklist::export_as(format, deck)` writes plain text, Arena or MTGO text, and returns only text that reads back through its parser as the deck the format can hold.

- **Arena**: `Commander`, `Companion`, `Deck`, `Sideboard` in order, printings kept, no maybeboard.
- **MTGO text**: names only; a companion goes in `SIDEBOARD:`; commanders are the last headerless block, so a list of commanders alone is refused. It is read back with the format named.

## Commander promotion and detection

- `decklist::promote_implied_commander(format, deck)` moves only Moxfield's first line (one copy, no commander marked); the server also moves the second when the two can pair (`deck::can_pair`). A Moxfield list with no flag, sideboard or stickers reads as plain text and is not promoted, so the user may name the site.
- Every importer keeps the command zone as `Section::Commander`; saved decks and precons keep it as their `commander` zone or board ([server.md](server.md), Choosing a deck).
- `detect` is decisive for flagged or headed Moxfield, headed MTGO, Arena with `About` and bracketed Archidekt; otherwise it falls back to plain text, which reads the same cards except an MTGO commander block.

## Name resolution

`resolve::resolve_deck(index, deck)` ties each entry to one card, in this order:

- **Printing**: set plus collector number names a printing and its card, unless the entry's name is another card's.
- **Card name**: folded for case, accents, ligatures, punctuation and spacing; faces as `A // B`, `A / B`, `A /// B` or `A/B`, or the front face alone. A trailing `(SET)` is retried as part of the name.
- **Other names**: flavor names, English digital printed names and a meld pair's `A // B`, tried last and never taking a card's own name. A flavor or digital name with no set also selects its one printing.
- A printing and name of different cards are `AmbiguousName`; a shared name is ambiguous; an unknown name gets up to five suggestions, never applied. `ResolvedEntry::matched` is `Printing`, `Name` or `OtherName`.
- `CardIndex::from_records` and `CardRepo::card_index` build the same index; `CardRepo::index_version` fingerprints it.

## Forge scripts

Forge's card scripts (GPLv3) cross-check the compiler (`forge-check`) and feed the translator (`translate-forge`). They are read at run time from an owner-provided checkout (`--forge <checkout>`) outside the repository; nothing of a script is stored. `forge-check` keeps only names, API, mode and key names, and counts; `translate-forge` writes proposals the checker judges against printed text like any other ([cards-dsl.md](cards-dsl.md)), never rules files directly. The only other engine whose data is read is phase-rs (below).

- **Format**: one file per card in `forge-gui/res/cardsfolder/<letter>/`; lines `Tag:body` (`A:` abilities, `T:` triggers, `S:` statics, `R:` replacements, `K:` keywords, `SVar:` sub-parts, `Oracle:`), faces split by `ALTERNATE`; a body is `Key$ Value` pairs split at pipes. The verb is `SP$`/`AB$`/`DB$` (an API such as `ChangeZone`), `Mode$` or `Event$`.
- **Translator**: `mtg-cli translate-forge <checkout> [--cards NAME..] [--stored] [--precons] [--out DIR]` (`crates/mtg-cli/src/translate`) maps scripts to proposals without a model; a construct with no mapper leaves its line out, so the card is `Partial`.
- **Cross-check**: `mtg-cli forge-check --forge <checkout> [--deck ..] [--top N] [--keys N] [--out FILE]` (`crates/mtg-cli/src/forge`):
  - `script.rs` reads items (API, mode, event, keyword, cost part), following named `SVar`s once; `Count$` and AI hints are not items.
  - `map.txt`/`map.rs` map an item with optional key conditions to our verbs (`Effect.Move`, `Trigger.StepBegins`); the rule with most holding conditions wins; `-` has no verb, `~` is bookkeeping; `also` and `variant` lines refine. A test checks every verb exists and the most used APIs are mapped.
  - `report.rs` groups unread cards by Forge API; a key on 90% of a group is a parameter and left out.
- An optional trigger Forge words with "you may" and Oracle does not stays mandatory (CR 603.5).

## phase-rs card data

phase-rs (MIT or Apache-2.0) publishes its parsed cards as one `card-data.json`. `mtg-cli refute --phase <file>` reads it from an owner-provided path outside the repository and compares facts (actions, amounts, targets, durations, "may", events, costs), never rules. It is data only: none of its code runs, nothing of it is stored, and the output names the file's SHA-256. A card it reads only in part (`Unimplemented`) never counts against what ours holds.

## Known combos

`crates/mtg-testkit/data/combos.tsv` holds the known combos of two and three cards that at least a hundred decks play. They are data of [Commander Spellbook](https://commanderspellbook.com), free to use with credit and never sold; nothing is fetched from its site.

- `node scripts/combos.mjs <combos.tsv> [--cards <cards.jsonl>]` writes the table from an export (a combo a line: popularity, mana, cards with their zones, results, id, whether it needs more). It keeps a combo when Commander allows its cards and `not_automatic.tsv` names none of them, and sorts the results by what they do to a game: it wins, it goes on without end (mana, draw, tokens, life), or it is mere value.
- The table holds 2,860 combos of two cards and 9,512 of three: 3,779 win, 5,718 go on without end, 2,875 are value.
- The bots read it once per process ([bots.md](bots.md#known-combos)).
