What was cut from each note, and why. One line per passage; the old text is in `git show aa7bebcd6:docs/<file>`.

All notes but the two lists: 163613 words before, 136962 after.

## docs/PLAN.md: 412 to 426

- Architecture: Mended: the crate mtg-features was missing from the table

## docs/agents.md: 809 to 1122

- Orchestrator rules: "effect sample count" (wrong: the list is `PLAYED`)
- Cloud packs: added, the rules every brief of a cloud pack repeated
- Order: added, lines of the two lists follow `research/order.tsv` while it is in use

## docs/bots.md: 10398 to 9420

- Head: finder table added; Approach split into Clock, Worth of a position, Search, Targets and questions, Combat, Priority and mana, Loops, Boss seats, Common sense (shape)
- Search: Mended: in Normal's simulations the other seats cast nothing and answer modes, cards and yes/no at random; quick policies for every question only for Hard and Very Hard (sim.rs, Search::quick, Settings::fair)
- Search: Mended: "Search (Normal, Hard): attacks and blocks are simulated" holds for Hard and Very Hard only (sim.rs, combat_search)
- Endgame: Mended: a play is made three times a turn, one that costs mana ten times (brain/mod.rs, REPEATS, SINKS); before, the text gave three for all
- Opening hands: Mended: the rule after two mulligans was missing (choices.rs, keep)
- Clock: Mended: a paced brain thinks "as a live table does": a live thought plays more answers a second now (performance.md, Bot thought; ROADMAP pf4d)
- Measuring, matches: Mended: `main-<level>` described as what it is, three settings at zero (bot_tournament.rs, Who::Main); modes `1v1` and `precon` added
- Windows table: Mended: four of 190 positions, not of 123 (suite.rs has 190 cases)
- Measured, race: Mended: the two larger clock samples (54.9 ± 7.1 % on 92 deals, 55.9 ± 8.3 % on 68) stand in the table, with the note that they were played with `Weights::rivals`, which commit b38028858 took out; the small sample of the present evaluation (45.8 ± 9.7 %, 36 deals) stands beside them
- From chess engines: race and mate rows (said in Search)
- Boss's Satchel: list of the cues (the code says it: mtg-core cue.rs, SatchelCue)
- Common sense: explanations of `without`, `sense`, `only`, `pack` said four times (one place: Common sense)
- Offers table: roadmap ids ai62c, ai65a (history)
- Measuring: full command lines and `examples/` paths of each program (the head of each file has them; one table of programs instead)
- Overlooked plays, Questions, Slips: `sense=52`, `sense=59` examples (said in Common sense)
- Measured: all seeds "from 1610000" etc. (one line: seeds below 1,971,000 are used); caveat rows "one without an end left out"
- Measured: rules that play even, one table row each (one paragraph with the numbers that bound them; the gains and undecided ones keep their rows)
- Measured: rule for keeping a rule, said three times (one place: Common sense)
- Measured, planeswalkers: seven of twenty rows of rejected middle forms ("three tenths", duels of the shared form, the first Hard row); counts of attacks in 100 pods (finished)
- Measured: slips, partial lists (smaller falls); same five pods of Hard with `Late`; suite before/after of rules 60 to 69; detector reading of the ten cases shortened (history)
- Measured: loops, the seed and turn detail shortened (history)
- Measured: "Tried and not kept" gathered from ten bullets into one table
- Measured: 2.4 to 3.5 times the former engine (said in performance.md, Playouts)
- Measured: Normal against `sense-12` in pods of duel decks and with `DECKS=auras` (55.0 ± 5.6 %, 50.7 ± 5.7 %) (even; two of the four samples stay out)

## docs/cards-dsl.md: 22226 to 13378

- Head: Summary table replaced by a finder table (said in Decisions, Execution, Support records)
- Files: exhaustive token list cut to examples (wrong: it lacked Incubator; `cards/tokens` says it)
- Files: Corpus section folded in; "newer download" made numbered steps; `MTG_UPDATE_CARDS` moved to the guide (reorder)
- Adding a corpus card: rewritten as five steps and a "A test reports" table (reorder)
- Adding a corpus card: Mended: "a Manual or Partial card is a row of NOT_VERIFIED" (wrong: the list is empty; a row is only for a card the engine cannot play as its file says, crates/mtg-testkit/tests/fuzz/corpus_cards.rs:32)
- Adding a corpus card: Mended: deleting the card's draft, record and meta was not said; the drafts test refuses an outranked draft (crates/mtg-cli/tests/it/drafts.rs:293)
- Vocabulary: node bullets that repeat the node's rustdoc cut (the code says it: crates/mtg-cards/src)
- Vocabulary: the author rules for one plain form gathered in one table, Plain form (reorder)
- Vocabulary: Mended: `CountersPutOn` counts how many times, not the counters (wrong: value.rs:959)
- Vocabulary: Mended: `Ce6Crews` triggers as the creature is tapped, not as the ability resolves (wrong: trigger.rs:756; line cut)
- Vocabulary: Mended: `Modify` is `ModifyPT`
- Read tier: Forge source subsection became rows of the table (finished: Forge is no longer run)
- Execution: Snapshots split into bullets (reorder)
- Triggers: long rows split by topic (reorder)
- Compiler: about 90 bullets of wordings per module replaced by rules for a writer and a family to module table (the code says it: each module's `//!` docs)
- Proposals and drafts: Paid runs cut to the guards of the line fill (finished)
- Proposals and drafts: Forge translator cut to the rules its code and tests keep (finished)
- Proposals and drafts: draft tools made a table (reorder)

## docs/chat.md: 1458 to 1458

- nothing cut: tight, true, and `ui78-gifs` works on the chat

## docs/data-sources.md: 2040 to 1984

- mtg-cli, Politeness: Mended: "retry three times" (wrong: three tries in all, mtg-cli/src/http.rs:53)
- mtg-cli, `refresh`: Mended: it also loads after a new release, not only when a file changed (refresh.rs, `plan`)
- Mana cost strings: Mended: `{S}` is read as snow, any whole number is read (mtg-core/src/mana.rs, `parse_symbol`)
- mtg-cli, `compile`, `coverage --snapshot`, `refresh`: row and snapshot columns (the code says it; server.md, Card support)
- Tokens and pictures: how the server fetches (said in server.md, Pictures)
- Forge scripts: `compare.rs` (the code says it)
- Mended: colours to American spelling

## docs/deck-check.md: 1728 to 1678

- Terms: Mended: "`Unchecked`: never checked" (wrong: kept for older clients, no deck is in it, mtg-cards/src/deck.rs:197)
- The deck state: hash line formats and `last_check` fields (the code says it: mtg-cards/src/deck.rs)
- The report: field list of `DeckReport` (the code says it: rest/)
- The report, `commander`: one long bullet split into four (shape)
- The engine's check: list of issue codes (the code says it: IssueCode); what a Normal table wants moved here from server.md
- Decisions 4: how the index is rebuilt (said in server.md, Precons)
- Mended: "colour identity" (wrong: the warning says "color identity")

## docs/delves.md: 8165 to 8110

- Head: finder table added; "Strength of a boss" is a section of its own (shape)
- Shape, themes: list of themes and final bosses in two bullets (one table)
- Shape, declare attackers: long bullet split (shape)
- Bosses, Record: field list shortened (the code says it: content/<theme>.json)
- Bosses, Loops: iterations and function names (said in bots.md, Loops)
- Bosses, Open advantages: wording of the chips at the table (said in web.md, Delves)
- Bosses, Encounter modifier: `not_with` and the files (said in Encounter modifiers)
- Bosses, Reinforcements: one bullet of nine facts (one table, all facts kept)
- Spotlight, Personality: sentence of weights (one table; the default Watchful of older runs added: personality.rs)
- Spotlight, Binding: the reasons of `Event::FocusShifted` stand at their exceptions (said twice)
- Endless: `Run.floors_cleared` (the code says it: run.rs)
- Relics: `since`/`until` and the two Maelstrom Crowns (said in Content generations)
- Events: `Offer::Discard`, `Offer::Surrender` (the code says it: run.rs)
- Run state: list of the 14 events (the code says it: run.rs, RunEvent)
- Content generations: table of 22 generations (history; each `*_FROM` constant says it: run.rs, relics.rs, map.rs, content.rs); how to add one is written down instead
- Interface: component names, theme tokens, layout of the camps, boss mode (said in web.md, Delves)
- Content: field list of a custom card (the code says it: content.rs)
- Tuning, knobs: one table by what they set
- Tuning, output: unchanged
- Tuning, balance table: Mended: the games asked every seat at every priority, `delve_sim` keeps the windows of a live table now (delve_sim.rs:309), so the command gives other numbers
- Everywhere: colour to color (American spelling)

## docs/deploy.md: 1076 to 1226

- Head: links to Release and Operations; Release is the first section (shape)
- Release: Mended: what the script needs, its defaults, the commands and what a missing `kubectl` skips were not told (scripts/release.sh); this is why the file is longer
- Release: trouble table with the refused, failed and rolled back release (shape)
- Parts: games resume and changed cards fail (moved to Release)
- Parts: Mended: `docs/magic.md` is in the manifests repo, not here (dead pointer)
- Card data: what the refresh does (said in data-sources.md, mtg-cli)
- Operations: probes as a table (shape)

## docs/engine.md: 14676 to 13844

- Head: finder table added; it also revives the pointers "Announcing" (announce/barred.rs) and "Paying" (mana_sole.rs)
- Shape: method list of `Engine` and list of decision kinds (the code says it: engine.rs, decision.rs; the list also lacked ChooseName and three more)
- Shape: seams for a new mechanic said once (said in Spells and abilities)
- House rules: field list and `FormatRules` method list (the code says it: mtg-core/src/house.rs)
- Teams: shared combat and shared life split into bullets (reorder)
- Commander, Companion, Attractions, Contraptions, Stickers, Campaign seats: procedures shortened to what the modules do not say (the code says it: their `//!` docs)
- Determinism and recovery: state-based actions and batches under a heading of their own (reorder); piles and sectors bullet (the code says it: r509_piles.rs, p170a_sectors.rs)
- Take-backs, Going back: refusal names (the code says it: take_back.rs, go_back.rs); the reasons stay
- Payment: one-way payment, helpers, payment sources shortened (the code says it: mana_sole.rs, help.rs)
- Payment: `OwnManaCost` bullet and the wishes of the automatic payment (the code says it: layers.rs, ce7_spend_wishes.rs)
- Priority options: the testkit's reference for `can_act` (the code says it)
- Refusals: table of `Why` replaced by the three readings that need words (the code says it: decision.rs:341; it lacked Counters, Part and `Mana.short`)
- Manual actions: list of own-only actions and testkit names (the code says it: manual.rs)
- Spells and abilities: split into four headings, long bullets split (reorder); small bullets on `OneOf`, `mana` color (the code says it)
- Announcement: Mended: the order of steps lacked splice and assist (wrong: announce/mod.rs:153)
- Announcement: split into What is offered, Costs, The way back (reorder); own optional costs, dash, painlands, any mana, splice, unpayable answers shortened (the code says it: their modules)
- Replacement: prevention event, testkit note (the code says it); shields shortened
- Triggered abilities: split in two (reorder); two bullets on players who left joined (said twice); list of files (the code says it)
- Combat and keywords: control change of attackers and of planeswalkers joined; "with at least one" rules, changed blocks (the code says it: r5502_*.rs, r115_blocks.rs)
- Continuous effects: speed bullets moved here from Verification (reorder); the unbuilt model marked as a design, kept for the open roadmap item; designations list (the code says it)
- Control: `ExileFound` (the code says it)
- Copies: Rooms shortened (the code says it: cle_room_half.rs)
- Rules of the game: lists of rule names for life, dice, legends, mana, coins (the code says it)
- Rules of the game: Mended: `CostPart::Changed` is `CostItem::Changed` (wrong: mtg-cards/src/cost.rs:412)
- Loops: Mended: `LOOP_WORK` sums permanents and stack objects, not permanents alone (wrong: loops/mod.rs:21)
- Extra turns: per-player history lists (the code says it)
- Preview, Stack forecast, Counted amounts: variant lists and the web's wording (the code says it)
- Verification: Mended: list of test binaries lacked plays, walks and cost; now a link (said in testing.md)

## docs/feedback.md: 1051 to 1048

- Giving it: Mended: the page says "Planned: is it this one?", not "Is it one of these, already planned?" (web/src/features/feedback/HelpSlot.tsx)
- Giving it, Reading it: long bullets split (shape)
- Nothing written acts: which characters are cleaned (said in server.md, Feedback); deletion with the account added from server.md

## docs/performance.md: 9957 to 8199

- Head: finder table; three rules said in many sections (load, 1 % between builds, digests, debug builds compare) stand once
- Client load: page of 551 kB with the later chunks (said twice); limits of the picture fetches kept
- Web client: columns Settled, Layout, Paint of the press table (ranges in one line); before-values of desk, motion and memory (history)
- Web client: Cause paragraph joined to its rules, rules as lists
- Precon views: Method with its runs of workers and pauses, before-values of Bello's static, per-card counts of the bound (history; the test holds them)
- Bot games: Rules paragraph of 30 lines (split by kind); "now 133 and 128" (history; the bounds 140 and 135 stay)
- Bot thought: Normal's measurement against the former code, three Hard declarations in M instructions (history; the share stays)
- Playouts: two tables of 17 rows, one per change (history; first and last state stay); Cause paragraph (each cause is the mirror of a rule); a thought in M instructions (said in Bot thought)
- Crowded boards: measurements in a table; the kept views and layers in one line instead of 24 numbers
- Game writes: p50 values, max of the 3 MB writer (finished)
- Move views: before-values and the runs with spectators (history: "show no cost"); totals of all messages; the three paragraphs on alike objects shortened
- Judging: 1,267 s at another load (history); the two bullets on writers and pairer joined to the rules
- Cards to read: Cause of the former lists (history); Mended: code points at "Read-backs", which was no name here: now a bold lead
- Cards to read, Allocator: second and third sample (said by the first)
- Card memory: `compile --all` with the former check (history)
- Questions: Limits kept; 9 ms and the per-thread keeping (history, joined to the rule)
- Game work: three runs each (one range)
- Profile: numbering and column of roadmap ids (history); table of the 20 costliest abilities (the first five stay, `checker_cost` prints them); names and seconds of four drafts; stalls under synchronous commit (finished)

## docs/player-stats.md: 3456 to 3517

- Head: finder table and link to the server's part added (this is why the file is longer)
- The pages: `/stats` as a list in page order; "Empty and failed states" is a heading (shape)
- Words: section restored, since web/src/features/stats/PlayerPage.tsx:212 points at it; rules first, then the reader results that decide them (repeated passage)
- Three directions: how the readers were made (said in ui-measure.md, Readers)
- Titles, Awards: rules as single sentences (shape)
- Facts: contents of the fixture (the code says it: tests/fixtures/stats.json)
- The fold: walk through `Table::from_setup` (the code says it: mtg-stats)
- Styles under Facts is now "Axes", so two headings no longer share a name (shape)
- Mended: colours to American spelling

## docs/protocol.md: 6334 to 6378

- Head: finder table added (shape)
- State projection: spectator sides, events, objects, modifiers and what a resolved ability leaves behind split into sub-bullets (shape)
- State projection: how the wording memo keys, list of battle and Ring fields (the code says it: wording_memo.rs, view.rs)
- Visibility: field names of Attraction, Contraption, Satchel and sticker counts (the code says it: view.rs)
- Sync contract: how the server projects (said in State projection)
- Lobby: `SeatDeck` fields (said in deck-check.md, Decisions)
- Talk: limits (said in chat.md, Limits)
- Decisions: one list became Clocks, The offer at priority, Questions, Costs and choices; how the words are made is a list of its own (shape)
- Payments: `Answer::Back` split; list of `StepChoice` variants (the code says it: decision_view)
- Auto-pass, Stops: which windows are default (said in server.md, Windows)
- Auto-skips: when `auto_pay` applies (said in server.md, Windows); the settings and the rules for single abilities are two lists (shape)
- REST bodies: list of endpoints, `by_hand`, test files (said in server.md; the code says it: rest/)
- REST bodies: `404 not_counted` (said in player-stats.md, Who sees what)

## docs/replays.md: 2202 to 2139

- A film: file walk of `films/reading.rs` and `films/shoot.rs` (the code says it); measurements in a bullet of their own (shape)
- The head: endpoints (said in server.md, Replays)
- Moments: functions named twice (the code says it); the statistics endpoint (said in player-stats.md)
- Play on: endpoints (said in server.md, Replays); the comparison split into sub-bullets (shape)
- Watching: "The keys are in the help of the table" (the page says it)
- Mended: colours to American spelling

## docs/server.md: 14212 to 13318

- Head: finder table added; purpose line rewritten (shape)
- Shape: janitor rules as a table; roster and presence fields cut (the code says it: mtg-protocol message.rs, presence.rs)
- Game work, Transport, Persistence, Resume: long bullets split; close codes and write guarantees kept as tables (shape)
- Transport: `Server::new`/`serve` signatures and the facts of `GET /api/games/{id}` (the code says it: server.rs, GameInfo)
- Persistence: columns of `games` and `seats` (the code says it: migrations)
- Accounts, Admin: admin set-up steps (said in deploy.md, Accounts); field list of `GET /api/me/games` (the code says it: MyGame)
- Seats and accounts: status order of `GET /ws/{game}` (said in Transport)
- Open games: signatures of claim, release and close; Teams and Join code have their own leads (shape)
- Spectators: chat limits, kept lines, numbers and marks (said in chat.md); what a side shows (said in watching.md); message flow (said in protocol.md)
- Tutorial table: what the bot does, the seats' names, the corpus of its cards (said in tutorial.md, Scripted table; the code says it: tutorial/)
- Bot seats: levels as a table; `Settings::BASELINE` (the code says it: mtg-testkit)
- Replays: how a film is made, stored and rebuilt, content of the head (said in replays.md)
- Game browser endpoints: how the `ETag` is hashed (the code says it: lobbies.rs)
- Choosing a deck: which rules the check applies (said in deck-check.md, The engine's check)
- Tournaments: request fields and the invite route (the code says it: rest/tournaments.rs); `TEAM_GAMES` off (finished: the constant is true, tournaments.rs:44)
- Delves: route list, leaderboard rules (said in delves.md; the code says it: delves.rs)
- Cards: parameter list and hit fields (the code says it: card_api.rs)
- Decks: `last_check` and how the state is derived (said in deck-check.md, The deck state)
- Player statistics: definitions and who sees whom (said in player-stats.md)
- Feedback: limits, meaning of the views, deletion (said in feedback.md)
- Card support, Reads, Art: response fields and table columns (the code says it: rest/, mtg-db)
- Windows: the answers given for a seat are a list of their own with bold leads (shape)
- Take-backs, Going back: message flow (said in protocol.md)
- Response clocks: clocks as one table (shape)
- Choice times: columns of the tables and what the command prints (the code says it: choice_times.rs)
- Pictures: Mended: "retry three times" (wrong: three tries in all, images/config.rs `attempts: 3`)
- Precons: Mended: a request waits 500 ms only while an older index is held, and without one waits for the build (wrong wording: precons.rs)
- Transport: Mended: 503 `server_full` past `MTG_MAX_GAMES` was not named
- Windows, rule 3: Mended: the own end step with "End my turn by hand" was missing (windows.rs:232)
- Configuration: Mended: `MTG_CLOCK_GRACE_SECS` takes at most 86 400 (config.rs:86)

## docs/testing.md: 3918 to 4124

- Head: finder table added (over 2,500 words)
- Commands: lines for `scripts/doc-links.mjs` and `scripts/order-lists.mjs` added
- Running: split into Slow tests, Test binaries, Build and Running, bold leads in Running. Mended: six places in the code point at "Build", which did not exist
- Test binaries: that a crate's integration tests share `tests/it/main.rs` added (CLAUDE.md)
- Costs: dev profile levels and allocator moved to Build; processor-time clocks to Test binaries, without the list of tests on the clock (a grep of `Stopwatch` gives it)
- Costs: names of the walks over every card (the code says it); before-values 66 and 32 minutes (history)
- Game modes: the `#[ignore]` line moved to Test binaries
- Judged games and Card walks: not touched (origin/cl-judge3 and origin/cl-engine9 change them; `git merge-file` of both is clean)

## docs/tutorial.md: 2530 to 2392

- Head: finder table added
- Page tours: Mended: the anchors `stats.*` were missing (anchors.ts)
- Steps: Mended: `block` takes one blocker and one attacker (step.ts)
- Anchors: table of 60 ids with openers (the code says it: anchors.ts, which holds id, label and opener); the groups, the `<name>` anchors and the opener rule stay
- Everywhere: colour, centre to color, center
- Coach, Light: Mended: wrong: the scrim is `--scrim` at 60 % opacity, not "40 %" (coachLight.tsx:16, index.css:201 and 321)

## docs/ui-abilities.md: 2163 to 2161

- Head: Mended: the file had no title
- "Wrong now": Mended: "its repair is a line of ROADMAP.md" (wrong: ROADMAP.md holds none of the six findings)

## docs/ui-audit-abilities.md: 2933 to 0 (gone)

- How it is measured: flow_count and what it cannot see -> ui-measure.md, How many questions a play asks; the scripted play and its terms (finished)
- What a play asks: shares 94, 73 and 3 % -> ui-measure.md and rule 5 of ui-design.md; table of chains (finished: rule 7, One question)
- Causes A to O: reasons of B, C, D, E, H -> column Because of the rules in ui-design.md; the rest (finished; I, K, L, M, N and O are covered by rules in Each kind and Where a step stands)
- Words of the questions: commands -> ui-measure.md, What a question says; table of counts (finished; the open rest is uw2b, us59a and us60a in ROADMAP.md)
- Flows, worst first: 45 rows with presses before the change (finished; present presses in ui-abilities.md)
- Not played to the end by hand (hand-over note)
- What is good and stays: Cancel, View table, even split, reasons, numbers on triggers, focus on the safe answer (said in ui-design.md, Decisions and What the rules rest on)

## docs/ui-audit-screens.md: 2092 to 0 (gone)

- The common jobs, before and now (finished; present numbers in ui-design.md, What people come for)
- Findings, ranked: 29 rows, all fixed (finished); the scale how often times how bad -> ui-measure.md, Ranking findings
- Predictions P1 to P20 (finished); "a change that does not beat the live version is taken out" -> ui-measure.md, Ranking findings
- Against live in the web bench: reasons for the dialog of a ready-made deck and for Delete in the menu -> ui-design.md, Prices paid on purpose; the kicker row (finished)

## docs/ui-design.md: 12129 to 12689

- Head: the list of sections in one sentence becomes a finder, topic to section (shape)
- Feel, Hick: six choices is said to be a habit and no limit (moved in from ui-research, Literature)
- Phase themes: Mended: the wash is 5 %, not "at most 6 %" (wrong: turn/phase.css:36)
- The board, legal: Mended: a gold ring with a dark gap and a glow, not "green ring, lifted 3 px" (wrong: cardSize.ts HIGHLIGHT.legal; the file itself said gold under Marks that can be seen)
- Hover and focus: Mended: "A legal object rises" (wrong: no such move in Card.tsx or the prompt styles)
- The hand: Mended: "lifted 4 px" (wrong: no such lift in HandFan.tsx); the dashed ring of a card whose only play is an ability added (cardSize.ts ABILITY_ONLY)
- Keys: Mended: M and Backspace were missing (cardSignList.ts KEYS, goBackText.ts)
- Detail and windows, Table layout Seats: two long bullets split (shape)
- Flows of several steps, table: numbers of findings and letters of causes replaced by the reason itself (the two files go)
- The line of steps, The way back: "as before" (history); what the engine keeps and rebuilds (said in engine.md, The way back)
- What the server gives: table of fields becomes one paragraph (said in protocol.md, Decisions, and engine.md)
- Order of work (finished)
- Predictions: table of eleven changes, presses before and expected (finished; the present presses stand in ui-abilities.md); the rule "one that is not better is taken out" moved to ui-measure.md, Ranking findings
- Predictions: "To test with people: modes at the card or in the panel, whether the last pick answering surprises" (uncertainty list; the guesses stay marked in the rules table)
- What people come for: the first of two numbers a row, before the change (history); rows sorted again by presses, then time
- What people come for: "What readers ... say" and "What this costs" become Prices paid on purpose, with two prices from ui-audit-screens (finished readers' result; reason kept)
- Priority: can_act, a draw that waits (said in server.md, Windows)
- Marks that can be seen: a card outside a board choice is dark (said in The board, row "the rest")
- Commands panel: Mended: "Search for a card", "Top to the bottom" are the labels (wrong: manual/panel/commands.ts:218, :244)
- New section What the rules rest on: findings of ui-research that decide a rule, with the links of measured ones
- Forecast table: untouched, since ui77-whole edits it

## docs/ui-measure.md: 3571 to 4046

- Head: finder added (shape)
- Run: Mended: `--no-pictures` was missing (web/bench/run.mjs options)
- Flows: Mended: abilities.mjs, asks.mjs and sight.mjs were missing from the list
- What a question says: the counts of question_words without a page (moved in from ui-audit-abilities, Words of the questions)
- How many questions a play asks: new, flow_count and its three shares (moved in from ui-audit-abilities)
- Ranking findings: new, how often times how bad, and the measure named before the change (moved in from both audits)
- An evening: untouched, since ui77-whole adds lines there

## docs/ui-research.md: 7458 to 0 (gone)

- How to read this: a complaint shows a problem and not its size; one source carries no rule -> ui-design.md, What the rules rest on; strength tags and the count of sources (finished)
- Sections 1 to 21: the finding that decides a rule -> one row each in What the rules rest on (20, lobbies: said already in What people come for and Game browser and lobby); single posts of players, other clients' release notes, "Not found" and "Our table" (finished or history)
- Literature: Hick, Miller, Doherty, choice overload, undo, icons, motion -> What the rules rest on; the other rows decide nothing here
- What to change, in order (15 proposals): the three still open are lines uk1, uk2 and uk4 of `research/order.tsv`; the others were not all checked against the code (the list: `git show aa7bebcd6:docs/ui-research.md`)
- What to keep (said in ui-design.md, section by section)
- What to test: ten open questions (uncertainty list); those a rule rests on stay marked as guess in Flows of several steps

## docs/ui-seat.md: 2392 to 2406

- Why this layout: "were built", "is built", "were shown blind" (history); sizes, readers and both tables of numbers stay
- Checks: Mended: a "Mana" lead, so the pointer in web/bench/flows/mana.mjs:2 is no longer dead

## docs/watching.md: 973 to 961

- Head: link to the server's part
- Sides: the bullet of a player who is out split (shape)
- A hand kept to oneself: how hiding reaches a batch already made (said in server.md, Spectators)

## docs/web.md: 23254 to 20938

- whole file: finder table added, long sections divided under headings (Regions, Pods, Strip and dock, Hand, Opening and end, Card faces, Preview, Card images, Lists, Manual menu, Prompts by kind, Pace controls), long bullets split
- Regions, controls row: "30 % of the main area between 288 and 480 px" (wrong: 288 px in the short form, else what the hand's row leaves up to 480; table/layout.ts:450 `controlsWidth`)
- Design system: page widths (wrong: Decks and the lobby are `wide`; DeckLibrary.tsx:183, Lobby.tsx:236)
- Design system: `useFitWindow` for Decks and the builder (wrong: they set a height of their own; DeckLibrary.tsx:183, Builder.tsx:352)
- Design system: the More menu's rare tabs (wrong: Learn and Review cards, not Card support; NavTabs.tsx)
- Stack and layout: chunk list (wrong: `quickplay` was missing; vite.chunks.ts)
- Prompts: `askedByCard` (wrong: false for every kind of `ASKED_BY_GAME`, also block piles and sectors; prompt/home.ts)
- Primary button: More ways to pass, Full Control menu (wrong: "Always yield to <ability>" and its list were missing)
- Delves: `bossSidesOf` (wrong: it is in table/selectors.ts, not layout.ts)
- Dev routes: view lists per route (wrong in part: /dev/precons has no `many`; replaced by a pointer to the `*Search.ts`); rows for /dev/stats and /dev/delve added; fixture contents cut (the code says it)
- End-to-end: decision-home covers every kind of question, not thirteen (wrong); header-fit: from 1280 px More holds the rare tabs, not none (wrong); `E2E_TURN_CAP` default 60 added
- End-to-end: descriptions of single specs (the code says it: the spec's Goal line)
- Learn: coach and gate behaviour (said in tutorial.md, Coach and Gate)
- Hand and side area, Chat: rules of the chat (said in chat.md); the module pointers stay
- Hand: "Ninjutsu out of reach", tab title wording (the code says it: handReason.ts, useTurnTitle)
- Prompts: Forecast, Stack hover, Card marks, Steps, Coach anchors shortened (said in ui-design.md and tutorial.md)
- Prompts by kind: ChooseName, ChooseReplacement, quick selection, one-line kinds (the code says it: prompt/kinds)
- Pods: crowns, contraption detail (the code says it: PodParts.tsx, statusChips)
- Preview: order of the head, state and keyword groups (the code says it: CardPreview.tsx)
- Manual menu: lists of entries and helpers (the code says it: offers.ts, panel/)
- Table feedback: list of effect kinds (the code says it: fx/model.ts, derive.ts); staging sizes (fx.css)
- Turn cues, Sounds, clocks: example sentences (the code says it)
- Replays: failed page, "Play on" wording (the code says it; replays.md)
- Accounts: Card support, admin, settings, tournaments and deck row descriptions (the code says it; server.md, feedback.md)
- Delves: what the scenes, lobby and results show (said in delves.md, Interface)
- Reviewing cards: button and key lists (the code says it: reviewKey), typed client list (net/reads.ts)
- Create and game pages, Lobby: example messages, field lists of Teams (the code says it: lib/teams.ts)

## Put back

A second reader compared the old and the new text and put back what was still needed:

- cards-dsl.md, The walk toward a clause: guards and ways to say a hole of a `czc_words.txt` row (the head of the file does not explain them, as the new text claimed)
- cards-dsl.md, Proposals and drafts: a `forge` draft is judged without repairs (`check_exact`)
- cards-dsl.md, Support records: pointer "Forge source" named a section that is gone; now "Read tier, Source"
- performance.md, Web client: no server change gains 3%
- performance.md, Playouts: noting creatures alike as they leave saves under 3%, and why
- protocol.md, REST bodies: timestamps are `YYYY-MM-DDTHH:MM:SSZ` (the rule for a new field was gone; only single fields' doc comments say it, and the cut list did not name the cut)
- player-stats.md, Words: the even share of wins stands only where the viewer "passed" it, not "reach" it (PlayerPage.tsx compares `wins > fair`)

## research/: which files are still read

No test and no script reads a table of `research/` but `order.tsv` and `order-prose.md`. Nothing here was deleted.

Still used, by a line that stays, a document or a program's default:

| File | Read by |
|---|---|
| `order.tsv`, `order-prose.md`, `order.md` | `scripts/order-lists.mjs`, its test, the owner |
| `causes.tsv` | `clchecks5`; `docs/cards-dsl.md` |
| `judge-1.*`, `judge-2.*` | `docs/testing.md` (Judged games), `jg4`; the form of the next round |
| `sample-2.*`, `sample-3.*` | `sm4`: how the next sample is drawn, and which cards it leaves out |
| `held-cl-read27.tsv` | `fm2a` |
| `writers-12-alone.tsv`, `pieces-5.tsv` (12 pieces open) | `czh6` |
| `writers-13-one-card-rows.tsv` | `czg1` |
| all `verdicts-cl-*.tsv` | together they are the record of which draft a reader judged: `rf1a` (57 without a verdict), `kf1`, `kf2`, `clx8` |

Finished, nothing that stays reads them:

- `cr-examples-cr1.tsv` to `-cr3.tsv`: the examples printed in the rules, played, with their result.
- `rulings-*.tsv` (15 files): rulings compared with the engine, with their result.
- `plays-mp3.tsv` to `-mp6.tsv`: mechanics played against each other, with their result.
- `writers-2.tsv` to `writers-9.tsv`, `writers-9-after.tsv`, `writers-10.tsv`, `writers-12-before.tsv`, `writers-13-before.tsv`, `writers-13-frames.tsv`, `rows-of-one-card.tsv`: states of the drafts between two rounds; `draft_gaps` makes the present one in about six minutes.
- `unread-drafts.tsv`: the list before the readings; the 57 left come from the verdicts.

## Fifteen questions to fresh readers

Two readers each, from the notes alone, no code:

| | Answered in full | Files opened | Reads and greps |
|---|---|---|---|
| Old notes | 26 of 30 | 60 | 85 |
| New notes | 30 of 30 | 41 | 80 |

Between the two, a first pair on the new notes missed one question each (when an interface change may be merged) and named where else they had to search; the notes were mended there. So the last pair measures notes mended for these very questions, and other questions may do worse.
