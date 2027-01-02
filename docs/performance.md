# Performance

How load time, table speed, bot load, payments, the checker's judging and the memory of the card jobs are measured, where the time goes, and the rules that keep them fast and small.

| Looking for                                                                 | Section                                                                                                                                                    |
| --------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Why is a page or a table slow to appear, a press slow to answer?            | [Client load](#client-load), [Web client](#web-client)                                                                                                     |
| Why is a deck list or a precon page slow?                                   | [Deck lists](#deck-lists), [Precon views](#precon-views)                                                                                                   |
| Why is a move slow at the server? What does `slow move` in the log say?     | [Profile](#profile), Server; [Move views](#move-views), [Questions](#questions), [Game work](#game-work), [Game writes](#game-writes)                      |
| What does an engine answer cost, and what must a change to the engine keep? | [Bot games](#bot-games), [Playouts](#playouts), [Bot thought](#bot-thought)                                                                                |
| What about huge boards?                                                     | [Paying on a crowded board](#paying-on-a-crowded-board), [Crowds](#crowds), [Thoughts in a crowd](#thoughts-in-a-crowd), [Crowded boards](#crowded-boards) |
| How much do bots take from the server?                                      | [Bot load](#bot-load)                                                                                                                                      |
| Why is judging cards slow?                                                  | [Judging](#judging), [Cards to read](#cards-to-read)                                                                                                       |
| How much memory do the card jobs hold?                                      | [Card memory](#card-memory)                                                                                                                                |
| Which program measures what, and what is slowest now?                       | [Profile](#profile)                                                                                                                                        |

Rules for every section:

- Instruction, allocation and call counts hold under load; a wall time does not, so it is given with its load. Two builds of the same work differ by up to 1% in instructions, by which small functions the compiler inlines: a change of that size says nothing.
- What is kept must equal what is made afresh. Each debug build or a test named under Bound compares the two.
- A change that only makes the engine faster leaves the digests of `priority_digest`, `action_cost --digest`, `board_cost` (`DIGEST=1`) and `thought_cost` as they were.

## Client load

- Method: the live site and a local production build behind `deploy/nginx.conf`, in headless Chromium through the DevTools protocol, cold then warm cache; throttled runs use 60 ms latency and 10 Mbit/s. API calls are timed with `curl`.
- Bundles: `vite build` with source maps, sizes per chunk at gzip level 9; `web/src/bundleBudget.test.ts` holds the budgets.
- Rules:
  - React and the router sit in a vendor chunk apart from the app code, so a release that changes app code only refetches the app chunks.
  - The build's precompressed `.gz` twins are served; the Latin font is preloaded; hashed assets are immutable for a year, the page `no-cache`.
- Page of a game: 513 kB of script in 10 files before the table stands, 147 kB in three files right behind it; a replay asks for 589 kB, `/` for 250 kB. The budget of a game's first visit is 535 kB.
- Pictures: the server fetches from the Scryfall CDN at most 8 at once, starts 25 ms apart, and a game's warm-up uses 4 of those slots, so a picture a player opens never queues behind it ([server.md](server.md), Pictures).

## Web client

How soon a page and a table stand, how soon a press shows its answer and how evenly the table moves, above all on a phone.

- Method: `node web/bench/speed.mjs --a <ref> [--b <ref>] [--only load,press,motion,memory] [--moves cast,pay] [--cpu 4,6] [--repeats 5]` builds both versions, serves them over HTTP/2 with the headers of `deploy/nginx.conf`, plays them in turn in headless Chromium and prints medians.

| Part     | Measures                                                                                                                                                                                                        |
| -------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `load`   | a first and a later visit to `/` and to a four-seat table on a phone (390x844, 150 ms, 1.6 Mbit/s), with every request, what loads twice and the script never run                                               |
| `press`  | ten moves of a four-seat Commander game from the press to the first change and the settled screen, with the script, style, layout and paint of Chromium's own trace, the elements styled and the bytes received |
| `motion` | frames over 16.7 and 33 ms at rest, on hover and in a drag                                                                                                                                                      |
| `memory` | heap, elements and listeners of a game of 40 turns and after leaving it                                                                                                                                         |

Medians on one machine, without the rules below → with them:

| Phone                                | 4x CPU                  | 6x CPU        |
| ------------------------------------ | ----------------------- | ------------- |
| `/` stands, first visit              | 2.83 → 2.38 s           | 2.97 → 2.68 s |
| `/` stands, again                    | 0.67 → 0.67 s           | 1.28 → 1.01 s |
| Table painted, first visit           | 5.45 → 2.37 s           | 5.68 → 2.58 s |
| Table asks its question, first visit | 6.88 → 4.72 s           | 7.45 → 5.19 s |
| Table asks its question, again       | 2.39 → 1.91 s           | 3.18 → 2.61 s |
| Requests of a first table            | 127 → 32 (789 → 713 kB) | the same      |

| Press, phone at 4x CPU | First change, ms | Frames over 33 ms | Script, ms  | Style, ms | Elements styled |
| ---------------------- | ---------------- | ----------------- | ----------- | --------- | --------------- |
| land                   | 71 → 55          | 2 → 2             | 296 → 307   | 326 → 225 | 4,613 → 1,106   |
| cast                   | 86 → 51          | 4 → 3             | 429 → 343   | 294 → 382 | 3,263 → 1,548   |
| pay                    | 215 → 121        | 3 → 2             | 424 → 359   | 530 → 254 | 7,437 → 1,690   |
| resolve                | 92 → 46          | 2 → 2             | 249 → 210   | 283 → 117 | 3,206 → 894     |
| target                 | 263 → 183        | 3 → 3             | 458 → 361   | 360 → 449 | 4,307 → 2,439   |
| attack                 | 170 → 96         | 1 → 1             | 344 → 228   | 243 → 333 | 2,047 → 928     |
| pass                   | 110 → 47         | 2 → 2             | 311 → 286   | 285 → 206 | 2,918 → 1,351   |
| turn                   | 118 → 63         | 10 → 7            | 1,001 → 800 | 908 → 319 | 16,287 → 3,094  |
| search                 | 112 → 67         | 5 → 4             | 500 → 410   | 445 → 177 | 6,904 → 1,675   |
| trigger                | 101 → 48         | 5 → 2             | 333 → 290   | 406 → 159 | 4,923 → 1,001   |

- The screen settles after 1.9 to 2.6 s: the last line of a notice fading, a length of its own. Paint takes 160 to 260 ms, layout 30 to 110 ms.
- On a desk at 1x the first change comes after 5 to 46 ms and styles 0.5 to 4.4 thousand elements. On a desk at 4x, hovering twelve cards styles 264 elements in 37 ms, with 4 frames over 33 ms; a drag takes 114 ms.
- Style of one frame on a phone at 4x follows the elements it styles again, 0.05 to 0.1 ms each. Leaving out every `:has()`, `:empty`, sibling or `:first-child` rule, every container query or every animation changes none of it.
- A game of 40 turns holds 16.9 MB, 12.6 MB after leaving; each further visit adds 0.2 MB, no element and no listener.
- A move at four seats sends 0.3 to 14 kB, a turn 28 kB in 21 messages (8 kB gzipped); the socket does not compress. A later visit loads under 2 kB. No server change gains 3%.

Rules for loading. A visit that finds its files one after another, opens its socket after the table's code and shares the line with the deck's pictures is slow, so:

- The page names the files of its address itself, in stages, what opens the socket before the table ([web.md](web.md), chunks).
- What a first table does not show loads right behind it. Play loads the table ahead.
- Pictures load ahead only after the table drew its own.

Rules for moves. Most style time goes to elements that did not change: a `:has()` on the page's root or the table is asked again at every change below it, an element that comes and goes as the last child of the table makes every `:last-child` rule count again, and a custom property on the table's root reaches every card. So:

- `:last-child` is asked only behind a class or an attribute; `vite.lastChild.ts` turns Tailwind's `divide-*` and `space-*` that way.
- A state the styles ask of the whole page is a mark on the root (`useRootMark`), never a `:has()` on what holds the table.
- What comes and goes beside the table stands in a parent of its own (`data-beside`).
- A theme's tokens stand on the parts that wear it.
- A decision brings its marks in its own commit (`prompt/opening.ts`).
- A region is memoized and a shut panel is not drawn.
- What opens over the table keeps its state in a provider under the table's component (`ChoiceOverlayProvider`), and what lies under it reads the few facts that seldom change (`OverlayPlaceContext`).
- A size is read from a `ResizeObserver`, not inside a commit.
- A shadow pulses in steps under a pixel (`your-turn-glow`), because each change of it is painted anew.

Bounds, all counted: `bundleBudget.test.ts` (kB and files of each first visit), `renders.test.tsx` (components each question draws at four seats), `beside.test.tsx`, `useRootMark.test.tsx` (no stylesheet looks down the whole table), `phaseCss.test.ts`, `TurnBadge.test.tsx`, `yourTurnCss.test.ts` (paints of the glow), `opening.test.tsx`, `prefetch.test.ts`, `icons.test.ts`, `lastChild.test.ts`.

### Late in a game

`node web/bench/late.mjs --ref <commit> --out <dir>` plays five tables of four seats with 33 permanents each, a person and three bots, at 1400x900 and 390x844 on a processor slowed four times, and counts a minute of play: frames over 50 ms and the style and layout in them, a press to the first change and to the frame that shows it, a question heard to shown, what moves without a press, lists that scroll by themselves, and waits with nothing new to see. `--read <dir>` prints kept runs side by side, `--profile` keeps the functions slow frames spend their time in. Counts, causes and what is mended: [research/late.md](../research/late.md).

## Deck lists

How fast the deck choosers (lobby, Create game, Delves, the Decks page) get their lists.

- Method: `EXPLAIN (ANALYZE, BUFFERS)` of the list queries, and a local release server with an account of 24 Commander decks timed with `curl` right after start and warm.
- Rules: a card's default printing is one index probe; a precon list's card fingerprint reads only its own cards; precon judgements are kept in `precon_judgements` ([server.md](server.md), Precons), so a restart of the same build serves them at once and a release serves them marked `judging` while new ones are built; the client caches each list and reads it again behind the cached copy.

## Precon views

How long a precon's cards take to open (`GET /api/precons/{code}`). A page's first build decides each card the library holds no decision on, and a decision reads the card's draft back through every writer.

- Measurement: a kept page answers in 0.02–0.09 s, also after a pause. Its build takes 0.04–0.44 s while the library holds the decisions, and 0.5–1.2 s after a start with kept judgements (load 18–50). The 199 pages hold 19.7 MB of JSON. Judged anew on every request, a page takes up to 0.26 s with the decisions held and 0.56–0.72 s while the index is judged again, because each request waits `FRESH_WAIT` for it.
- Rules for pages: a page is built once per stamp of the index and kept as its JSON for the whole process (`precons/pages.rs`), so a repeat judges and words nothing on whatever thread serves it, and requests at once share one build. A page takes its code from the held index of the same precons instead of waiting for the index to be judged again.
- Rules for writers:
  - A card's verdict reads its draft back once: the library keeps the clauses that differ with the card's decision.
  - The pairer writes each ability once, and while one write lasts the writers keep each ability's whole wordings by form (`written_memo::whole`). A writer that rewrites a selector into another form and writes that runs every writer once per form, not once per path to it.
  - A list of wordings takes new ones by look-up (`compile/read/distinct.rs`), and a writer that adds at most a few stops wording at the last one it adds.
  - The readers' words and the JSON of an ability are kept while a write lasts (`written_memo::plain`, `ability_json.rs`). Shapes a writer compares with are built once per process.
  - The steps of an `If` are written between two markers (`w4a_if.rs`): past the first 4,096 wordings such a twin keeps one wording of each ending, because only the words between the markers are taken.
  - Dropping repeats earlier changes which wordings a writer that counts from the front takes, so a change here is held against the fingerprints of `words_cost` ([Profile](#profile)).
- Words at the table: `rules_words` and `table_words` stop at `MOST_WORK` (`written_memo::bounded`), counted by the bytes of each ability written anew and the wordings walked, so every machine words the same abilities; an ability past it shows its printed line.
- Bound: `crates/mtg-cards/src/compile/read/tests/written_memo_bounds.rs` holds the abilities that take longest and the wordings kept equal to those written anew, also for triggers whose event the event writer words after stand-ins. `crates/mtg-server/src/precons/page_tests.rs` holds one build per page and stamp, equal to a page built anew, and a new build after a verdict, a compiled row or a precon.

## Bot load

How bot thinking shares the server with requests, sockets and the database.

- Method: `cargo run --release -p mtg-server --example bot_load` plays three in-memory games of one passive person and three Very Hard bots, pinned to 8 cores for 90 s, and prints the latencies of the game browser's list, a static list and one game's page.
- Rules: every search stops at its deadline and frees its thinking slot ([bots.md](bots.md), Approach); thinking slots are half the cores and one per game ([server.md](server.md), Bot seats); lists read each table's published status within `STATUS_WAIT` (150 ms) instead of waiting on a slow write; a game whose person left closes after `MTG_BOTS_ALONE_SECS` however its bots play on.

## Bot games

What a seeded bot game of `mtg-testkit` costs. Most of it is the priority options (`priority::priority_options`), which the server works out for every decision too.

- Method: `cargo run -p mtg-testkit --example priority_digest [games] [family...]` plays seeded games of several deck families at two and four seats, among them those whose cards trigger and replace from other zones than the battlefield, and prints a digest of every decision offered, answer given and event that followed per family.
- Rules, once per state:
  - The abilities of the battlefield that every card judged reads (the static abilities that name spells, the rules that let mana be spent as another type) are picked once and kept with the layers, also in a state with nothing to derive (`layers/picked.rs`).
  - While the options of a decision are worked out, the ways of each card, the mana abilities of each player, the spend traits of each object, the payment of each spell and each card as the spell it would be on the stack (`rf1a_on_stack.rs`, a copy of the game with its layers worked out anew, made only where a static ability changes more of spells than how they are paid) are read once per state of the scope (`faces::remembered`).
  - The objects, histories and tallies of a state are shared with its clones until one side changes them (`shared_objects.rs`), so a face view or a hypothetical state copies only what it changes. A face view keeps its layers with its state's and drops them with them.
- Rules, cheapest first: a card with no way to be cast from its zone is judged before anything a way would read (`ways::hindrance_noting`); a price of mana alone reads no mana sources for the objects it takes.
- Rules, reading only what may work:
  - An object takes the facts of its card as it is made (`card_facts.rs`: an ability that works outside the battlefield, a characteristic-defining one, on any face or added by a keyword). Replacement gathering, trigger detection and state triggers read only the objects whose abilities may work where they are: every permanent, and a card elsewhere whose facts say so, one that is face down, a permanent's or cast another way, or one the layers hold. They are listed once per state and dropped with the layers (`GameState::working_objects`).
  - A card outside the battlefield with no characteristic-defining ability is its printed characteristics.
  - A permanent's abilities are read where the layers keep them, not collected. A static ability that copies nothing reads no condition for the copy pass (CR 707). The departures scan nothing while every seat plays.
- Rules, once per game, thread or process: a commander's color identity is read as the game is set up; the keywords given to a spell are read once per card; the abilities a keyword adds are built once per thread; the Commander fuzz decks read each corpus card's color identity once per process (`commander_cards.rs`).
- The keyword table and the loop counts hash with the fast hash of the state fingerprints. A loop's shape keeps SipHash, because the log holds it.
- Bound: `crates/mtg-testkit/tests/cost/main.rs` counts with dhat the allocations of the first 600 answers of a seeded four-seat bot game as the engine applies them: at most 140 an answer and 135 a priority pass on average. The seats play fixed synthetic decks (`decks.rs`), built from the seed alone, so only an engine change moves the count, never a new corpus card.

## Bot thought

What a Very Hard bot's thought costs: it thinks until its deadline, so a cheaper answer is a wider search ([bots.md](bots.md), Clock).

- Method: the `mtg-testkit` example `thought_cost [games] [positions] [first seed] [iterations]` collects decisions worth a search from seeded four-seat Commander games, thinks a fixed number of rollouts at each and prints a digest of the answers; `--timed SHARE` gives each thought that share of the live clock, `LEVEL=normal` takes another level. Callgrind with `--collect-atstart=no --toggle-collect='thought_cost::thought'` counts the thoughts alone.
- Measurement (`thought_cost 1 2 0 4`, 12 rollouts of 2,861 answers): 956 M instructions, 334 k an answer, against 2,510 M with every playout worked out whole. Priority options take 27% of it, trigger detection 20%, state-based actions 9%, the layers 8% and copying states 1%: playing out is all of a thought, and no part of it stands out. On the live clock a thought plays 8,700 answers a second against 3,500, so 2.2 times the rollouts.
- Cause: most of an answer was worked out before or is read by nobody. A copy of a state would work its layers, rules in force and checks out again, every pass from seat to seat would make the checks before priority again, most seats of a rollout pass whatever they could do, and 88% of the passes over the layers give what the pass before gave.
- Rules:
  - A copy that changes by events alone keeps what was worked out (`GameState::twin`). The checks before priority hold until an event other than priority's own (`checked.rs`).
  - A search names the windows whose options it reads and the engine offers a pass alone at the others (`Engine::set_reading`, `brain/reading.rs`), except where a loop may be found: none while no seat plays by itself, none at the empty stack a simulation ends at.
  - A window the seat always passes or has no play for and a payment that pays itself redeal no table.
  - The layers stand over an event no effect in play reads (`layers/still.rs`; [engine.md](engine.md), Continuous effects). The triggered abilities that watch are listed once per state of the layers (`Watchers`).
  - A simulation moves its game by pointer (`Box<Engine>`, `brain/sim.rs`), and the sources of the mana spent are shared by the copies of a spell, a permanent and a snapshot (`Snapshot::spent_from`). The same answers take Normal 8.3% fewer instructions (2,400 decisions, `LEVEL=normal thought_cost 6 400 2590000`) and Very Hard 2.5% fewer (`thought_cost 2 6 2595000 6`).
  - Blocks that differ only in which of several like creatures makes them are forecast once (`brain/fights.rs`): a fifth to two fifths of a Hard declaration on a crowded board.
- Bound: `crates/mtg-testkit/tests/game/playout_copies.rs` plays copies that leave options out beside the game rebuilt from its log, event for event. `layers/still.rs` holds how many passes a table of effects takes over ten events and compares every kept result with a fresh one, as each debug build does at every event.

## Playouts

What an engine answer costs where a bot plays its candidate moves out: every instruction saved there is a wider search at the same clock.

- Boards (`mtg_testkit::playout_boards`, four seats each; their scripted plays stand in `PlayoutBoard::scripted`):

| Board    | What stands there                                                                      |
| -------- | -------------------------------------------------------------------------------------- |
| `big`    | late in a game, 48 creatures of every kind, anthems, triggers and Equipment            |
| `tokens` | tokens with counters under anthems                                                     |
| `rocks`  | lands and artifacts that make mana, some of them any type another permanent could      |
| `early`  | the fifth turn                                                                         |
| `swarm`  | 75 Goblins whose Krenko makes 300 more at once under two doublers, each with a trigger |
| `raid`   | a Stormsinger that copies the tokens of the turn into an attack on four seats          |
| `sweep`  | 100 creatures that die at once under each seat's death trigger                         |
| `hoard`  | mana rocks and 40 Treasures a seat                                                     |

- Method: the `mtg-testkit` example `board_cost [board|all] [answers]` plays each board on for 400 answers as a rollout does (`Search::quick`, `Engine::set_reading`). Callgrind with `--collect-atstart=no --toggle-collect='board_cost::play_on'` counts them alone; `CARDS=<file>` keeps the cards of the boards, whose corpus takes callgrind minutes to load. `DIGEST=1` prints a digest of every question, answer and event.
- Measurement (`board_cost all 400`, M instructions; `swarm` for 166 answers, `raid` for 35):

|                                                               | big   | tokens | rocks | early | swarm | raid             | sweep | hoard |
| ------------------------------------------------------------- | ----- | ------ | ----- | ----- | ----- | ---------------- | ----- | ----- |
| Everything worked out at each event, for each permanent alone | 2,226 | 3,502  | 1,755 | 342   | 852   | 603 (55 answers) | 380   | 2,273 |
| With the rules below                                          | 504   | 407    | 588   | 86    | 184   | 239              | 123   | 1,776 |

- What a thought pays for ending among thousands of permanents ([Thoughts in a crowd](#thoughts-in-a-crowd)), in instructions of these boards: `early` +0.11%, `raid` +0.01%, `tokens` +0.15%, `sweep` +0.17%, `hoard` +0.18%, `big` +0.24%, `rocks` +0.33%, `swarm` -1.3%.
- What the list of those that act, `layers::Told` and a question that a simulated play borrows instead of copying save there: `swarm` 18.3%, `raid` 2.1%, `hoard` 1.4%, `sweep` 0.9%, `rocks` 0.6%, `big` 0.5%, `early` 0.2%, `tokens` 0.0%; the digests are the same.
- On games as they are dealt the gain is smaller: a bot game (`action_cost 1 4 0`, 1,552 answers, 32 turns) takes 779 M instructions, 0.50 M an answer.
- What is left: the forecast of blocks (34% of `raid`, most of it the damage steps it plays out), the mana options of a board (15% of `swarm` and `hoard`, 13% of `rocks`), what a permanent was as it left (9% of `raid`; most of it the first pass over the layers, so noting creatures alike once saves under 3%), whole passes while an effect counts or picks by other permanents (6–8% of `big`, `tokens`, `rocks` and `raid`).

Rules:

- **Changed permanents alone**: an event that changes a few permanents works out those alone (`still::Left::Except`; [engine.md](engine.md), Continuous effects). An effect names what it reads: one whose reads are not named (`still::of_mod`, `of_condition`, `of_amount`: `Reads::ALL`) drops the layers of every permanent at each event. 21 of the 2,999 static abilities of the corpus that change what permanents are read everything, and `layers/still/walk.rs` holds the count. What the log of the turn or the source itself keeps reads `Reads::PAST`: any event may write it, so an effect on its own source alone is worked out alone after each and one on other permanents runs the whole pass. A size, or a condition a permanent holds to for itself, that counts permanents of one type reads that type alone (`of_size`, `Reads::KINDS`): the changed permanents are patched and stay so while none came to be of the type or stopped being it (`counts_stand`). An effect that lasts while one permanent has a counter reads that permanent.
- **A permanent judged before it enters** (CR 614.12): the state with it on the battlefield is made once for a batch, from what is kept of the state before (`replace/mp6_entering.rs`, `Judged`), not once for each replacement effect.
- **Who is tried**: the search for dependencies (CR 613.8) tries an effect only against one that touches what it reads, and a selector that tells each permanent by itself only on the permanents that one changes (`Pass::next`, `changes_who`). One Aura that takes abilities among a hundred others would else be tried against every static ability of the table, again after each effect: a game of 61 turns (`long_games`, deal 2142171) is thought out in 37 s instead of 113 s. What one round of a layer finds of an effect stands in the next unless the effect that applied touches it (`layers::Told`). `layers/crowd.rs` bounds the tries.
- **Lists kept with the layers**: watchers, replacement effects and what works outside the battlefield are kept with the layers and dropped with them. Such a list is mended for the objects an event changed (`layers::lists_but_for`) and made afresh when an effect that reaches others came or went.
- **Those that act**: with 256 permanents and more, what the player with priority may do is asked of those alone that may have an ability to activate (`GameState::acting_permanents`), a list kept and mended like the others. With fewer the list costs more than it saves (+1.9% on `sweep`, +1.5% on `hoard`).
- **Cheapest question first**: a check asks what is cheap and rules most out first (the time, the tap, the type), and whether a thing can be done stops at the first way.
- **Checks that stand**: a check whose answer hangs on the permanents alone stands while an event leaves them (`checked::holds_permanents`). Whether anything in a game can set a controller is read off its cards (`card_facts.rs`) before it is asked of the board (`control_watch.rs`).
- **Sharing**: triggers of one event and copies of a state share a card and a snapshot by `Arc`; characteristics are borrowed (`characteristics::borrowed`); tokens that come together are read once and the mana of sources alike is worked out once.
- **Order**: objects and layers lie in lists sorted by id (`by_id.rs`).
- **Rules as printed**: what a pass over the layers reads of the rules, which sees permanents as printed, is kept apart from the rules in force (`rules::RulesCache`).
- **No reasons**: a playout is not told why a card cannot be played (`priority::as_playout`).

Bound: each debug build compares what is kept with a fresh result at every reading, so the bot games of the `fuzz` families prove it.

- `layers/changed.rs` holds which events work out one permanent and which all. `layers/still/walk.rs` plays every static ability of the corpus whose reads are named over a random run of events and compares each reading with a new pass. A second walk puts what looks at cards elsewhere beside cards that measure hands, lands and life totals there.
- `tests/game/playout_copies.rs` plays copies that leave options out beside the whole game. Proptests compare tokens that come together, the mana of random sources under random rules and the copies of a state with the same worked out one by one.
- The `cost` family of `mtg-testkit` bounds the allocations one more permanent alike adds in a debug build, whose slow twins it counts too: a source of mana 20 an answer, a token 51, a creature destroyed 7 and a trigger of a crowd 38.

## Paying on a crowded board

- Bounds: `crates/mtg-engine/src/mana_scale_tests.rs` (60 and 120 sources of every kind), `web/src/features/table/prompt/paymentScale.test.tsx` and `web/e2e/pay-crowd.spec.ts` (`?prompt=pay-crowd`, `pay-crowd-120`; the pay step opens in under 1 s at 2 and 4 seats, 1400 and 390 wide).
- Rules: permanents alike are one choice in every payment search; a payment stops growing once it has more parts than mana to use; the client tries the greedy payment first, caches its answers per decision, adds at most four sources that cost mana and gives the benefit of the doubt after 60 payments; the engine answers affordability from one-mana sources first and refuses at once a cost above everything the sources make.

## Crowds

What one move costs with so many tokens alike in play (`mtg_testkit::crowd`): a pass, a trigger of each, an attack with all, half of them more at once, and all of them dying, each beside a rule that changes them.

- Method: `cargo run --release -p mtg-testkit --example crowd_cost [crowd|all] [tokens...]` plays each crowd and prints the time of its answers, the slowest, the events, a digest of the game and the memory held. `node web/bench/crowd.mjs --url <dev server>` times the page: the tokens arrive, one taps, all tap.
- The same games: `crowd_walk [seeds] [creatures] [answers]` plays random games over mixed crowds (`crowd::mixed`) and prints one number for each from the state hash and the question after every answer, so two builds that print the same lines played the same games.

The whole move and its slowest answer, in ms, on a cloud machine with four cores (profiling build); "before" is the engine without the rules below:

| Move                                        | Engine | 100       | 300       | 1,000       | 3,000          |
| ------------------------------------------- | ------ | --------- | --------- | ----------- | -------------- |
| A pass (3 answers)                          | before | 0.1 / 0.1 | 0.1 / 0.1 | 0.5 / 0.3   | 1.3 / 1.0      |
|                                             | now    | 0.1 / 0.1 | 0.1 / 0.1 | 0.4 / 0.3   | 1.4 / 1.0      |
| One trigger of each (three answers a token) | before | 16 / 4.6  | 135 / 34  | 1,489 / 354 | 15,127 / 3,498 |
|                                             | now    | 6 / 0.9   | 19 / 3.1  | 169 / 18    | 2,588 / 146    |
| An attack with all (20 answers)             | before | 1.0 / 0.3 | 2.6 / 0.9 | 12 / 4.8    | 71 / 30        |
|                                             | now    | 1.0 / 0.3 | 2.4 / 0.7 | 8 / 2.5     | 28 / 8         |
| Half as many arrive (4 answers)             | before | 0.7 / 0.6 | 1.6 / 1.4 | 9.5 / 8.9   | 125 / 124      |
|                                             | now    | 0.7 / 0.5 | 1.1 / 0.9 | 3.4 / 2.9   | 15 / 13        |
| All die (4 answers)                         | before | 1.1 / 1.0 | 4.2 / 4.0 | 25 / 25     | 232 / 231      |
|                                             | now    | 1.1 / 1.0 | 2.7 / 2.5 | 11 / 10     | 39 / 37        |

The game keeps about 1.1 kB for each event of its log.

- Page (development build, 1400x900, desktop speed), from the change to the second frame after it: 100, 300, 1,000 and 3,000 tokens arrive in 235, 253, 244 and 271 ms, one taps in 188, 231, 234 and 237 ms, all tap in 89, 72, 88 and 117 ms. Equal tokens are one pile, so the page holds 2,766 elements whatever their number, 2,977 in ten piles; the layout needs no change.
- Rules: an event asks only the watchers that can hear it (`triggers/heard.rs`); equal triggers are found equal by what they share and not compared one by one (`triggers/alike.rs`); the objects on the stack and the permanents of a loop's point are read as runs of equal ones (`loops/shape.rs`); a patch of the layers moves what was kept (`layers.rs`, `Kept::take_before`); a copy of the engine shares the log (`engine/log.rs`). An attacker is found by its id (`CombatState::attacker`), and the next triggers stand at the front of the queue. What is left is one pass over the board an answer, mostly the offers of the player with priority.
- Limits: what one effect and one answer may do is bounded ([engine.md](engine.md), Bounds), and so is the log of a game ([server.md](server.md), Game work).
- Bound: `tests/cost/main.rs` holds what a trigger allocates for each permanent more and `layers/changed.rs` what a death copies, by counts; `tests/walks/crowds.rs` plays random games over mixed crowds in a debug build, which compares everything kept with a fresh one.

## Thoughts in a crowd

How long a bot thinks among thousands of permanents, where a single answer of the engine takes longer than its clock ([bots.md](bots.md), Clock).

- Method: the `mtg-testkit` example `crowd_thought <level> <table|all> [permanents] [answers]` lays the tables of `crowd::Throng` (token doublers with an Astral Dragon in hand, a mixed crowd, tokens alike under an anthem, creatures under Coats of Arms) for three seats and prints the longest thought by kind of question, in processor time.
- The longest thought on the live clock, in seconds; "before" stops between the steps of a search alone:

| Table     | Normal before, 1,500 | Normal, 1,500 | Hard, 1,500 | Normal, 18,000 | Very Hard, 18,000 |
| --------- | -------------------- | ------------- | ----------- | -------------- | ----------------- |
| `doubled` | 1.8                  | 0.3           | 1.0         | 0.3            | 0.9               |
| `mixed`   | 7.8                  | 0.6           | 1.2         | 1.1            | 1.0               |
| `alike`   | 2.6                  | 0.3           | 1.2         | 0.5            | 1.0               |
| `counted` | 2.5                  | 0.8           | 1.2         | 0.7            | 1.1               |

Before, Hard at 18,000 permanents does not end a thought in 50 s.

- Cause: the clock was read once for so many events, steps or passes, whatever each of them walked over. Between two readings lay whole passes over the board, the pairs of every attacker with every blocker, a worth worked out again for each pair, and the words that tell a person what each order of replacement effects comes to, worked out by making the tokens up to forty times over.
- Rules:
  - A walk says how long it is (`halt::spend_on`), and the flags and the clock are read each 64 units of work, about eight events. Outside a work that can be given up nothing is counted.
  - A thought without a clock ends after so much work, so the same seed gives the same game (`clock::WORK`).
  - A playout is asked its questions without words (`priority::as_playout`), and a person's question of replacement effects leaves out what each choice comes to where working that out takes too long (`replace_results::MOST_WORK`).
  - Of a crowd of equal triggers that resolve one by one a seat thinks over a part (`brain/together.rs`; [bots.md](bots.md), Loops).
  - Above 250,000 pairs of attackers and blockers the sure damage takes each blocker to stop the hardest hitter.
- What is left: `mixed` at 19,800 permanents takes 6 GB before a bot thinks, 9 GB in a debug build: the layers note each effect for each permanent it changes (`Held::applied`), and thousands there change all others.
- Bound: `tests/game/brain_throng.rs` lays 19,800 permanents, where a battlefield holds 20,000 (5,000 for `mixed`), and holds that each level ends its thoughts below the server's deadline, and that a thought without a clock gives the same answers twice.

## Crowded boards

What a game costs on boards past anything a table reaches by hand (`mtg_testkit::stress`): counts of the whole board on every permanent, a sweep of hundreds of tokens under sixteen Coats of Arms, hundreds of triggers at once, a stack of sixty questions, copies of copies, an Aura on every creature.

- Method: `cargo run --release -p mtg-protocol --example stress_table all 200 20` plays 20 answers with 4 seats of 200 permanents each and prints the mean and the slowest of every stage; batches are those of all four seats and a spectator. `BOTS=6` adds a Very Hard bot told to stop after 0.5 s.
- Measurement at 200 permanents a seat (4 cores, half of them busy):

| Board    | Answer, mean and slowest        | Slowest batches | Catch-up of a seat that joins |
| -------- | ------------------------------- | --------------- | ----------------------------- |
| mixed    | 92 and 285 ms                   | 404 ms          | 1.4 s                         |
| tokens   | 186 ms and 3.5 s (the sweep)    | 3.4 s           | 3.0 s                         |
| triggers | 69 ms and 1.1 s (30,605 events) | 228 ms          | 247 ms                        |
| stack    | 1 and 2 ms                      | 24 ms           | 52 ms                         |
| copies   | 59 and 212 ms                   | 241 ms          | 1.6 s                         |
| Auras    | 13 and 63 ms                    | 220 ms          | 195 ms                        |

- The view of one seat takes at most 52 ms. Memory peaks at 430 MB, 890 MB with the 30,605 events. At 400 a seat the mixed board takes 476 ms and 1.5 s, 1.1 s and 4.3 s. A Very Hard bot stops at most 1.6 s after its time.
- Kept views and layers take a quarter to a half off the mean answer and halve the batches (`stress_table all 60 6`). On the board of copies they save little: a pass there takes 47 M instructions, four fifths of it the cards of every zone that each Maskwood Nexus and Arcane Adaptation picks for itself.
- Rules: a pass over the layers keeps the counts it makes and the sets its effects apply to until an effect writes what they read; what is worked out of one state is kept for all viewers of a batch; a tax and a chapter ability are looked up at the permanents that have them; the stack forecast gives up past `MAX_WORK` ([engine.md](engine.md), Continuous effects, Stack forecast).
- Limits: a sweep works the layers out once for each death, so 680 deaths under sixteen Coats of Arms take several seconds; one action that sets off 30,000 events makes a message of 18 MB. The server gives a game's work up at its limit ([server.md](server.md), Game work) and the state before the action holds.
- Bound: `crates/mtg-protocol/tests/it/crowded_boards.rs` holds every stage on all six boards under a third of that limit in a debug build and restores each game; `crates/mtg-engine/src/layers/crowd.rs` holds the kept counts and sets equal to those made afresh.

## Game writes

How long a move waits for the database: the append of its events and the records of its game.

- Measurement: on the live database over 5 days, 537 `COMMIT`s of the log took over 1 s (mean 1.32 s, max 3.56 s); the statements before them take milliseconds. On a local Postgres whose flush takes 400 ms longer, a flushed commit takes 402 ms and one that does not wait 0.02 ms. Eight small committing writers beside the appends do not change them (p99 5.6 ms); a writer of 3 MB rows does (p99 644 ms) and so does a checkpoint (max 408 ms).
- Cause: a commit that waits, waits for the WAL flush, and the flush for the replicated volume (Longhorn). A commit that does not wait still needs room in `wal_buffers` (4 MB here): while a flush runs and the buffers are full, it waits for that flush.
- Rules:
  - The writes of a game run `SET LOCAL synchronous_commit TO OFF` (`pg_store::unflushed`): the log's appends and take-backs, joins, lobby decks and teams, the start, and the server's own verdict on a card that failed. Only the result, an admin's end and a failure wait, each after the table has the last events ([server.md](server.md), Persistence, names what each may lose).
  - The games have connections of their own (`GAME_CONNECTIONS`), so a page that holds the others stops no move.
  - What the server writes beside the games comes in small rows (read-backs 200 a statement).
  - An append of 100 ms or more is logged with its share of connection, statements and commit.
- Bound: `crates/mtg-server/tests/it/pg_records.rs` notes the commit mode of every write of a whole bot game by a trigger: only the one that finishes it waits; with that write held for a second the table still sees the last move at once, and `GameOver` only after it. `pg_store.rs` there checks that a plain write on the same connection still waits.
- Proposed for the cluster: `wal_buffers` of 64 MB, so an append finds room while a flush runs, and `max_wal_size` with `checkpoint_completion_target` 0.9 set so checkpoints come by time and spread out.

## Move views

What a move's views cost (every viewer's view of the state before and after the move, `project_events`) and what its passes for seats read to decide (`Running::skip_idle`).

- Measurement: `move_load` with `GAMES=1 MOVES=200 WORKERS=1` under callgrind (164 moves, four viewers): 3.9 M instructions a move for the views, the passes for seats 4.0 M, the question after the answer 5.1 M ([Questions](#questions)), the answer 1.1 M. Views built whole for each viewer before and after the move take 12.9 M. Median move 3.2 ms, mean 5.2; views 1.3 ms (240 moves, load 4).

Rules:

- **Kept views**: what the last batch showed is the state before this one. The actor keeps what each viewer saw at the end of the last move with the state it was seen in (`KeptViews`) and the next batch starts from it; a cut of the log, a snapshot or a state that is not the one kept forgets it. A viewer that joins is built whole.
- **Shared views**: three of four viewers read the same words on nearly every object. The view of an object says while it is built whether anything in it asked who looks (`Sight::viewer`); one that did not is every viewer's (`OpenViews`), one that did is built for each. What a view hangs on is found by reading, not listed by hand.
- **Words once**: the words of an ability depend on the ability alone, so the views word each ability once per server (`wording_memo.rs`, by value, at most 16,384 kept for each writer). Wording them anew for each view takes 271 M instructions a move. The stack forecast is worked out once per state (`forecast_cache.rs`).
- **Passes read only what they decide on**: the key of the ability on top of the stack (`AutoYield::of`) and the name of a trigger's source (`ObjectView::name_of`) are read off the object as a spectator's view shows them, without building that view, and only for a seat that holds a yield or a rule. Building the whole view instead takes 6.6 M instructions a key and works out forecasts no view shows. A decision's automatic answer is worked out once for its verdict and its pass.
- **Alike once on the wire**: an object that equals an earlier one of its message in all but its id crosses as `{id, like}`; a token's event has no definition and a trigger's cause no snapshots, which the page does not read. The largest message of a `swarm` falls from 678 to 292 kB, of a `raid` from 232 to 195 kB, of a `sweep` from 131 to 89 kB (`mtg-protocol` example `board_views [board|all] [answers]`, the boards of [Playouts](#playouts) seen by four seats and a spectator; it prints a digest of every message). The page drops a frame over 1,048,576 characters (`MAX_FRAME_CHARS`).
- **Mana a seat can make** (`mana_tally.rs`): `mana_tally/reach.rs` asks for the most the sources could make first and keeps the last 32 answers of a thread by what was asked. On a hoard of 40 Treasures a seat this takes a tenth of asking the solver for one mana more at a time (435 M against 4,518 M instructions for the views of 12 answers); a debug build compares both.
- **Watched sides**: each side somebody watches is one viewer more, however many sit there (`Seats::followed`), and one nobody watches costs nothing. The first view of a new side is made at the next message of the actor, not at the next move, and stands after 92 ms at the median, 192 ms at the slowest. `WATCH=6 SIDES=4` lets six spectators of `move_load` sit on four sides, `TURN=8` moves them on every eight moves and times the first view from there.

Bound, all over seeded games:

- `crates/mtg-protocol/tests/it/view_wordings.rs`: the batch of every move and every viewer's whole view after it are byte-identical with the words kept and worded afresh; the opening words at most 40 abilities, a later move at most 12 and the later moves at most 0.5 a move.
- `crates/mtg-protocol/tests/it/pass_reads.rs` checks every key and name against the whole views and counts no view or forecast built for them (`object_views_built`); `crates/mtg-server/src/running/pass_reads.rs` holds the same while every seat yields and holds rules.
- `crates/mtg-protocol/tests/it/kept_views.rs` holds the batches of steady, joining and forgotten viewers byte-identical with views built afresh, and the object views a batch builds under 55% of those.

## Judging

What judging every card costs (`coverage --all`, `analyze_with`): each card is compiled, and compiled rules are read back against the printed text (`proposal::differing`) as the server decides them.

- Measurement: the `mtg-cli` example `checker_cost --only judge` under `perf stat`, less a `--setup` run of the same build (8 G); callgrind on one card in 100 (`--every 100`). The 32,643 Commander cards of the Oracle Cards download take 0.72 T instructions and 93 s (load 30–59), and 6.60 T without the rules below. The writers take 80% of it, and 15,205 of the 31,054 compiled abilities equal one written before (21% of the writers' time).
- Cause: the readers compare a clause with every wording of their tables (about 940 comparisons a clause), so normalizing both texts of each comparison afresh (`same_text`, `same_written_text`) would be 80% of judging, and of compiling; reading a card back compiles it again, and the pairer's shared sentences write both abilities again.
- Rules:
  - A text's normal form is kept per thread for each way of comparing (`tokens/forms.rs`, at most 65,536 texts each, more than the wordings of any one ability, emptied when full).
  - `compile` keeps its last card per thread, so the read-back reuses the clauses the judgment compiled. A rules file that plays is judged without compiling its card. The predefined tokens load once per run.
  - The pairer keeps the wordings of the last abilities per thread (`proposal/lately.rs`, 64 abilities and 65,536 wordings at most), because a proposal, its merge and the card that comes out hold mostly the same ones. Its shared sentences take the wordings it keeps ([Precon views](#precon-views)), and its passes share one list.
  - The writers ask whether a text holds a word before they set up a search for it (`seek.rs`).
  - A writer that looks a wording up in the list of an ability asks first whether it changed it (`rk4_all_creatures`), or adds through `distinct.rs`: read through once for each wording, a list of 98,310 wordings takes 57 s, else 15 s.
- Bound: `scripts/judge-diff.sh [BASE] [--every N]` builds `checker_cost` at the base and in the working tree, the base in a target directory of its own, judges every card with both and compares, card by card, the rules source, state, blockers and rules digest and the read-back verdict and wording of every clause; run it after a change to the comparisons, the pairing or the judge.

## Cards to read

What the drafts that wait for a reader cost the server: `GET /api/reads` (asked for the badge on every page), `GET /api/reads/bulk`, a start and a changed row.

- Measurement: the `mtg-cli` example `read_cost` reads the drafts of the repository back as the lists ask it. One in 13 of 4,025 (310 drafts, 4 idle cores) takes 50 CPU-s and 13 s on every core, a draft from under a millisecond to 7 s (Caustic Bronco). With the read-backs held, the 310 are decided in 0.04 s on one thread and the report of a deck of a hundred of them takes 2 ms.
- **Read-backs** hang on the rules, the printed card and the sources of the card crates, so each is made once and kept under a digest of the three: in one table for every library of a process (`mtg_cards::read_backs`, at most `MOST_READ_BACKS`) and in the table `read_backs` for every process ([server.md](server.md), Judging), which the server of a release and the job after it fill. A library built again takes over the decision on each card whose compiled row, draft and verdicts are the same.
- **Lists**: one run judges the waiting drafts for every request, on at most a quarter of the cores; a list answers with what is judged and how many are to come.
- **Allocator**: over a quarter of a read-back's time is `malloc`, `free` and the moves between them, spread over a hundred writers (no function has 10% of its own), so the server, `mtg-cli` and its tests run on mimalloc: 43.6 instead of 57.1 CPU-s for one draft in 300, the most memory held 345 instead of 337 MB. Test builds optimize the allocator too (`Cargo.toml`): unoptimized it gains nothing.
- Bound: `crates/mtg-server/src/judging/tests.rs` counts read-backs: a second server on the same database makes none, a verdict none, a changed draft or compiled row one; two requests start one run and a list never waits for a draft that is held up; judging runs on at most a quarter of the cores. `mtg_cards::read_backs` holds a kept read-back equal to one made afresh, and `crates/mtg-cards/tests/it/decisions.rs` the decisions taken over equal to a fresh library's.

## Card memory

What the card jobs hold at their peak: the post-release Job runs `compile --all` and `coverage --all --snapshot` under a 2 GiB limit, the daily `refresh` runs under 4 GiB (`docs/deploy.md`).

- Measurement: `scripts/card-memory.sh [--refresh]` fills a scratch database from the cache and prints the peak resident memory of each job (GNU time); it fails when one is over `MTG_MEMORY_LIMIT_MIB` (1,024). On the full card set (32,654 Commander cards, 17,289 compiled rows, 6,624 drafts, 24 cores): `compile --all` 459 MiB, `coverage --all --snapshot` 437 MiB, `refresh --force` with every row stale 532 MiB.
- Cause: reading a draft back (its writers' wordings) holds up to 120 MiB at once (Nylea's Presence). A drafts check that reads every draft back on every core and on a copy of the library, only to learn whether the draft loads, peaks at about 1 GiB on 24 to 96 threads.
- Rules: the drafts check decides whether a draft loads from its rules and proof alone, which is all that decides it (`Library::drafts_left_out`, one row at a time, no copy of the library), so the cores of a node barely count (514 MiB on 4 threads, 521 MiB on 24). `compile` writes each batch of 500 rows once it is full and never holds every compiled row. Each card job stays under 1 GiB.
- Bound: `scripts/card-memory.sh` after a change to the compiler, the drafts or the writers; `partial_draft` checks that the rows left out without the library are those `with_drafts` leaves out, whatever they read back as, and `compile::rows_written_in_small_batches_are_the_rows_written_at_once` the batches.

## Questions

What the first question an ability asks costs: the clause it marks in the ability's words (`compile/read/render/asked.rs`).

- Measurement: the slowest answers of seeded bot games take at most 10.7 ms in the engine (`slow_answers`, 109 events), while the `asking` stage of a move (`mtg_server::moves`) can take 100 to 300 ms with a handful of events. One clause takes 134 M instructions on average and up to seconds: of 2,178 abilities (`words_cost --asked`), 223 take over 100 ms for all their clauses, 99 over 250 ms and 26 over a second (Wakanda Forever, Stay Hidden, Stay Silent, Domri Rade).
- Cause: the clause is found by writing the whole ability again with a stand-in for the effect that asks, for up to four widths and two stand-ins, each write bounded alone (`MOST_WORK`).
- Rules: words and clauses are kept for the whole server (`wording_memo.rs`), not per thread, because the pool's idle threads end after 10 s and a move after a long thought would word everything again. As a game begins one thread words the cards of its decks and the clauses of every effect that may ask (`words_ahead.rs`, `word_card`), at most 2 s a card and one game at a time; a move that comes first words what it needs itself. With 30 s of looking at the opening hands (`move_load` with `LOOK_MS=30000`) the slowest question takes 32 ms and the mean 0.3 ms, against 124 and 2.0 without.
- Limits: keeping the writers' tables from one stand-in to the next takes 27% off, but changes the clause of some cards, since what a writer gives hangs on which ones wrote before it.
- Bound: `wording_memo.rs` holds that a second thread words nothing the first did, and `words_ahead.rs` that every card of two games is found worded.

## Game work

What handing each move to the game pool costs ([server.md](server.md), Game work).

- Measurement: `move_load` with `GAMES=2 MOVES=400` (560 moves, 4 seats, `profiling` build, 4 cores, load 1 to 1.5): the median move takes 8.4 to 9.8 ms with the pool and 8.7 to 9.4 ms on the runtime's workers, so the difference is below the noise.
- Giving up: the loops that can run long (an event folded, an internal step, a pass over the layers, trigger detection, the mana searches, the writers) ask whether the work around them was given up and leave it by unwinding (`mtg_core::halt`), so its thread ends and a bot's search gives its slot back at its deadline, also inside an engine step. The question reads the flags and the clock every eighth time; it is 0.03% of a thought's instructions.
- Rules: the engine's state is copy-on-write and the kept copy leaves the log out (`Engine::without_log`), so the length of the game does not enter its cost.
- Bound: `tests/game/halted_moves.rs` gives up answers on crowded boards at several moments and plays them again; `game_pool.rs` and `bots.rs` hold that a work and a search given up end and free their slot.

## Profile

How to measure each part, and what is slowest. A wall time carries the load (`uptime`, 24 cores) it ran under.

- Method: instruction counts (`perf stat -e instructions:u`, less a `--setup` run that only loads the cards and builds the decks), allocation counts (dhat) and call counts, which hold under load; callgrind gives the share of each function. The examples build as release code with line tables: `cargo build --profile profiling -p <crate> --example <name>`.
- Engine: `scripts/profile.sh engine [games] [seats] [seed]` prints the instructions per answer of the `mtg-testkit` example `action_cost` (seeded Commander bot games; its `--invariants` adds the checks of the test games, 28% more instructions); the example `action_allocs` prints allocations per answer and their sites. Shares: `valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*play_game_with_bots*' target/profiling/examples/action_cost 1 4 0`, then `scripts/profile.sh top <file>` and `calls <file> <regex>`.
- **Server, `slow move`**: the game actor times the stages of each move (engine, asking, views, append, records, announce) and logs them at debug under `mtg_server::moves`; a move over `SLOW_MOVE` (250 ms) is a `slow move` warning (`crates/mtg-server/tests/it/slow_moves.rs`). Look at its longest stage first: engine in [Game work](#game-work), asking in [Questions](#questions), views in [Move views](#move-views), append in [Game writes](#game-writes). The `mtg-server` example `move_load` (`GAMES`, `MOVES`, `WORKERS`) plays four-seat bot games through the actors on the local Postgres and prints each stage's mean, p50, p95 and share, and the serialisation per message.
- Checker: the `mtg-cli` example `checker_cost` compiles every Commander-legal card of the Oracle Cards download, judges them all and times every ability's writers (`written_variants`); `--only compile|judge|write` runs one phase, `--every N` takes a slice for callgrind, `--setup` only loads the cards and `--dump FILE` writes every verdict (`scripts/judge-diff.sh`).
- Writers: the `mtg-cards` example `words_cost OUT.tsv [--limit SECONDS] [--jobs N] [--only SLUG,SLUG]` times every ability of the corpus and the drafts in worker processes and prints per ability the wordings, the distinct ones and a hash of them sorted and in order; two outputs with equal hashes word every card alike. The 25,897 abilities take 10 minutes of CPU, 3 over ten seconds each and 74 over one.
- Web: `MTG_PROFILE=1 pnpm exec vitest run src/features/table/updateProfile.test.tsx` prints the commits, rendered and whole-tree milliseconds and CPU milliseconds of each kind of game update at 4 and 12 seats of 40 permanents (a tap, a step and an answer commit the table once, a decision twice: its words come in a deferred commit; no update sets off a nested one), and the same with `renders.test.tsx` prints the components each question draws; `web/bench/speed.mjs` times the built client (Web client); `pnpm build` gives the chunk sizes `bundleBudget.test.ts` holds.
- Tests: `scripts/profile.sh tests` ranks the binaries of the last gate and full runs and the slowest tests on record (`~/.cache/mtg-check`), slow-list entries marked; `cargo test --workspace --no-run --timings` times each compile unit.

### What is slowest

| Finding                                                                | Measure                                                                                                                                                                                                                     | Command                                                                                                                                       |
| ---------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| A move is spread over its question, the passes for seats and the views | 15 M instructions a move: the question's clause 5.1 M (nearly all of it in a few first questions), the passes 4.0 M, the views 3.9 M, the answer 1.1 M                                                                      | `move_load` under callgrind with `GAMES=1 MOVES=200 WORKERS=1`                                                                                |
| An engine answer is mostly whole passes over the layers                | 0.50 M instructions (`action_cost 1 4 0`, 1,552 answers); an effect that counts or picks by other permanents drops the layers at the events that write them                                                                 | callgrind ([Playouts](#playouts))                                                                                                             |
| Judging the drafts anew takes minutes                                  | 2,432 drafts take 660 CPU-s on 4 cores and ten of them two fifths of that; with the verdicts kept the test ends in seconds                                                                                                  | `slow-cards` in the folder of the kept verdicts ([testing.md](testing.md), Kept verdicts); `words_cost --only`; `scripts/profile.sh tests 20` |
| The opt-level 3 crates' unit tests are the largest build units         | a cold `--no-run` build: 3,046 unit-seconds in our crates, 609 s wall at 8 jobs (load 11–24); `mtg-cards` unit tests 535 s, `mtg-engine`'s 331 s, `mtg-cards` `it` 247 s; `mtg-testkit` and `mtg-protocol` build at level 1 | `cargo test --workspace --no-run --timings`                                                                                                   |
| Live log writes stall                                                  | appends of 331 and 347 ms and a record of 413 ms without synchronous commit, in two four-seat games ([Game writes](#game-writes))                                                                                           | the live server log                                                                                                                           |
| The writers take most of a checker run                                 | 32,643 cards: compile 97 s (16,118 generated), judging 115 s, writers 120 s for 31,054 abilities (3.9 ms and 15.9 wordings each); 1.56 T instructions (load 29–53)                                                          | `checker_cost`                                                                                                                                |

The checker's costliest abilities (`checker_cost`) are Slimy Piper 0 (1.3 s, 34,150 wordings), The Sword of Kahless 0, Brenard, Ginger Sculptor 1, Sanctum of Calm Waters 0 and Draconic Intervention 1; the top 20 are 8.2% of all writer time.
