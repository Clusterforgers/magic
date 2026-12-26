# Roadmap

What is open and in which order; designs live in the other `docs/*.md` files, open card items in `docs/cards-backlog.md`.

An item is one piece of about 15 minutes and one line: the outcome. The commit that finishes it deletes the line, turns a leftover into a new lettered item and, for a new area, adds it under "Done". A claimed item reads `[~]` with its branch, pushed before work starts.

## Status

- Live at https://magic.hivemindcloud.dk (k3s, `docs/deploy.md`); `scripts/release.sh` releases a landed batch.
- Cards: all 32,643 Commander cards play automatically (Verified 24,862, Read 4,623, Unverified 3,158); re-run `mtg-cli compile` and `coverage` before quoting newer numbers.

## Order of work

1. Live game: the cards friends marked (`mtg-cli fix-marks`) and games that ended in `failed` (`docs/deploy.md`, Operations), then the "Live game" items.
2. Table and prompts, one validator walk per batch.
3. Cards (`docs/cards-backlog.md`): the Forge translator drafts, the checker judges, agents build the readers, writers and engine pieces at the top of the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`).
4. Tooling, Product, Delves, Polish in any order; (dep) runs alone between rounds.
5. The sweep (the pf lines) runs beside the card rounds, the largest measured share first (`docs/performance.md`, Profile); pf3 runs while no card writer agent works.

Rules: structure (how abilities, characteristics, events, costs or views are shaped) runs first and alone; a stub fill follows in any order. Support is computed, so a card turns Verified without an edit once the engine runs its primitives. A cluster ends with its corpus cards Verified, templates and goldens for its wordings, a fuzz deck under every invariant, hidden-information tests and current bindings. A new event, decision or view field comes with its web support in the same piece.

## Done

- Foundations: workspace, lint rules, CI on release, local Postgres, the React stack.
- Card data: Scryfall and MTGJSON import, deck-list parsers and exporters, `mtg-cli`, the daily refresh (`docs/data-sources.md`).
- Engine: zones, turns, priority, stack, combat, layers, replacement and prevention, planeswalkers, battles, copies, face-down, loops, control and text changes, counted amounts, take-backs (`docs/engine.md`).
- Card language: the DSL, readers, renderer and goldens, writer composition, mode costs and widened choices of modes, the corpus ratchet, stored `card_rules`, the Forge translator, a gap ledger that names the unwritten part, counted trigger conditions, rule and entering writers of the gap ledger, crewing alone, cast permissions and limits, one-effect modes (`docs/cards-dsl.md`).
- Protocol and server: generated bindings, game actors on a bounded pool that one slow game cannot hold up, sockets, persistence (game log commits that skip the disk wait), views that word each ability once and passes that build none, accounts, lobbies, open games, replays kept as films, card images, tournaments (`docs/protocol.md`, `docs/server.md`).
- Player statistics: facts per finished game and seat folded from its log, kept with a version, five style axes proven with bots, `/api/stats` for those who played together (`docs/player-stats.md`, Facts).
- Choice times: anonymous sums of how long each kind of choice takes per release, printed by `mtg-cli choice-times` (`docs/server.md`).
- Game flow: auto-pass, clocks, yields, stops, Full Control, going back a step, priority by team, team sight.
- Formats: Commander with every partner kind and companion, Two-Headed Giant and N v N teams, Unfinity Attractions and stickers, Unstable Contraptions.
- Feedback: players write briefly with one tip at a time and see what became of it, an admin reads and plans it, nothing written acts by itself, card marks have a daily limit and are taken back per account (`docs/feedback.md`).
- Talk: one chat for players and spectators in the lobby, at the table and on the watch page, with emoji and calls by name, reactions to lines and to the table, bubbles, mutes and GIFs behind a key (`docs/chat.md`).
- Manual play: the Commands panel, by-hand clauses, manual actions, fix marks.
- Web: the table with lanes, decision homes, the controls dock, middle bar, card preview inspector, marks for what each card is doing, a player's pod that names what matters in its piles (`docs/ui-seat.md`), legible play, feel, reach gate, lobby, deck builder, precons, review screen, Learn course, player stats with awards on the end screen (`docs/web.md`, `docs/ui-design.md`, `docs/tutorial.md`, `docs/player-stats.md`).
- Bots: four levels that never stall a game (`docs/bots.md`).
- Delves: the co-op boss rush with four themes, bosses, relics, rewards, votes, endless descent, leaderboard (`docs/delves.md`).
- Interface measure: 153 flows played on two versions at three sizes, fresh readers, two controls, the live version's baseline (`docs/ui-measure.md`).
- Testing and deployment: scenarios, invariants, fuzz, `scripts/check.sh`, two images, the Helm chart, nightly backups, card jobs under 1 GiB, the profile harness (`docs/testing.md`, `docs/deploy.md`, `docs/performance.md`).

## Live game

- [ ] (d1b) The release script's steps as a GitHub Actions workflow on a published release (`docs/deploy.md`)
- [ ] (lv2b) The `magic` chart takes the three probes of `docs/deploy.md`, Operations
- [ ] (lp2a) A loop that makes a permanent each cycle runs thousands of iterations in one shortcut: trigger scan, target lists and state-based actions no longer read every permanent (Kiki-Jiki with Pestermite at four seats: 400 iterations take 2.3 s, shared by target lists 35 %, state-based actions 29 % and the full priority options 15 %)

## Table and prompts

- [ ] (pd1a) Your creatures at four seats of 34 permanents each on 1400x900 are 60 px or more (58 with opponents at the 44 px floor)
- [ ] (a2f) The real database holds every precon printing (`fetch scryfall --printings`), so the table draws precon art
- [ ] (mb5) `/dev/table?cards=real` reads a card fixture of its own, so the asking card's art shows without a running server
- [ ] (uw2a) The last 1.2 % of the corpus' triggers and 2.6 % of the drafts' (`question_words triggers`) say what they do as they are ordered: those a keyword or a frame gives (champion, warp, a Siege) beside a printed trigger, and lines the card keeps by hand
- [ ] (rp1a) The boss fights played before v0.2.114 have a film: the code of v0.2.113, run once on a copy of their logs, writes pages that are brought to today's format (`docs/replays.md`, Games without a film)
- [ ] (ch2) The GIFs of the chat are tried with a real KLIPY key: the shape of its answers, its picture hosts and the key's limits (`docs/chat.md`, GIFs)
- [ ] (fb1a) "Take back all marks" also takes back an account's `correct` verdicts, or shows them, so a hostile approval is found as fast as a false report (`card_marks.rs`)
- [ ] (pw1) A Playwright spec that plays the flows of the dev table (`/dev/deal`) and asks every decision kind

## Cards

- [ ] (mp4c) Every option and yes-no question has words of its own: "The first option" (Kaya, Fiery Gambit, villainous choices), the empty question of a "you may" that chooses first (World Queller, Dr. Eggman), and a replacement names the card it moves (Library of Leng)
- [ ] (st1c) Stunning Strike reads whole: writers for "tap enchanted creature and remove it from combat" and "As long as enchanted creature isn't legendary, it doesn't untap during its controller's untap step."
- [ ] (dk1b2b) The other Sieges' unread clauses: enter triggers of Invasion of Ergamon, Kamigawa, Karsus, Lorwyn and Regatha, and back-face lines of Eldraine, Ergamon, Fiora, Kamigawa and Regatha
- [ ] (dk1c4a) The soulbond cards the compiler leaves out: Donna Noble, Joint Assault, Doom Weaver, Imperious Mindbreaker, Breathkeeper Seraph, Mirage Phalanx, Flowering Lumberknot, Tarelily, Azra Matchthrower
- [ ] (sa23b) `semantic-audit` reaches 70% precision by reading DSL forms that hold a clause otherwise (trigger filters, `Shield` and `Rule` replacements, `Sum`/`When`), on a fresh 40-finding sample
- [ ] (rf1a) The drafts `mtg-cli refute` ranks above the proven cards' 95% line (about 1,000) are read from the top until the faulty share falls to that of random drafts (21%)
- [ ] (rf1b) The drafts of the second API run (commit `7219fa9f9`) that drop a clause are written again as a batch
- [ ] (fg1j) `translate-forge`: the about 950 proposals that read back as other text name the DSL or writer wording to settle (`check-rules --gaps` over `proposals/forge`)
- [ ] (fg2) Audit 100 random translated cards the checker calls Verified before promoting in bulk; the review dialog shows "from Forge" (`meta/<slug>.json` `source`)
- [ ] (fg3t) `translate-forge` gaps by cards blocked (`translate-gaps.tsv`): `duration:Perpetual`, `keyword:StickerSheet`, `trigger:CrankContraption`, `effect:Draft`, `key:Seek.RememberFound`
- [ ] (fg3c) `translate-forge` `Mismatch` translations split into wording differences and wrong translations, and the mappers fixed
- [ ] (un33c) Stickers left: named sticker kinds (Bird Gets the Worm, O-Saurus, Rocketship), "whenever you put a sticker" (Make a Splash), "with a name sticker on it", stickers kept through public zones
- [ ] (un33d) Attractions: a database test of the lights a stored deck's Attraction deck plays with
- [ ] (t3c) DSL amounts for what an earlier effect did and for a cost's mana value, and a partner by creature type (Foul-Tongue Shriek, The Knight of Land Drops)
- [ ] (cg1) Gate: every corpus card is Verified or played through manual clauses, fuzz games with a deck from each cluster pass every invariant, and a four-seat Commander game plays from the lobby to a winner in the web

## Tooling

- [ ] (pf1l) A face view of a card outside the battlefield keeps its state's layers and rules in force while its face changes nothing they read (now each view works out its own: sharing the layers takes 1.1% off an engine answer)
- [ ] (pf4k) The effects of the corpus name what they read (`layers/still.rs`: of the modifications, conditions and amounts that read everything the most played first), so a dealt game keeps its layers over an event as the measured boards do (whole passes are 42% of a thought)
- [ ] (pf4l) Who controls the creatures in combat is asked only when a permanent in play, or one that just left, can set a controller, given and copied abilities included, not when a card of some library can (19% of a bot game, 3% of a thought; `combat::w7d_leave_on_control_change`)
- [ ] (pf4a) An event runs no whole pass over the layers while an effect counts or picks by other permanents: each effect keeps its set and amount until an event writes what it reads (`docs/engine.md`, Continuous effects; at most 12% of a playout, `docs/performance.md`, Playouts)
- [ ] (pf4b) The writers give an ability the same wordings whatever was written before it, so the stand-ins of a question share the rest of the ability and no first clause takes over 100 ms (`docs/performance.md`, Questions)
- [ ] (pf4e) The set of a static ability that names cards in several zones ("the same is true for creature cards you own that aren't on the battlefield") is kept for the pass like one of permanents (`layers/counts.rs`; four fifths of a pass on the copies board)
- [ ] (pf4f) `bot_tournament` measures what two times the rollouts are worth in games won, at the live clock and at half of it, over some hundred games on a quiet machine
- [ ] (pf4d) A paced brain's work (`PACED_WORK`, 1,300 answers a second) follows what a live thought plays out now, two and a half times as much, with the Delves difficulty measured again
- [ ] (pf4h) The loop watch counts what an event changes instead of the whole board at every priority (3% to 10% of a playout; `loops/shape.rs`)
- [ ] (pf4i) The forecast of blocks plays a combat without triggers or replacement effects out by its sums alone (34% of a playout on a board of tokens; `forecast.rs`)
- [ ] (pf4j) The ways a card in hand can be cast are kept while no permission, turn or step changes them (5% of a playout; `ways.rs`)
- [ ] (pf1c) Live moves stay under `SLOW_MOVE` (250 ms): the `slow move` warnings of a week of live games name the stage of each, and a stage over budget becomes its own line
- [ ] (pf1o) A change of a writer judges every card within two minutes on 24 cores: the abilities `slow-cards` in the folder of the kept verdicts names (over 5 s each) take under a second (`docs/performance.md`, Judging)
- [ ] (pf1p) No ability has over 2,000 wordings, held by the `mtg-cards` example `words_cost` (251 of the 25,897 of the corpus and the drafts have more, Spinal Embrace 717,904): the checker compares the parts of a sentence instead of every sentence
- [ ] (pf4g) The live database gets `wal_buffers` of 64 MB and checkpoints by time (`docs/performance.md`, Game writes), and a week of `slow append` warnings says what is left
- [ ] (pf6a) Tokens created together enter as one batch for the layers: a hundred of them cost one pass, not a hundred (Redoubled Stormsinger, Rionya)
- [ ] (pf5a) The header's menus and tooltips load behind the first page (18 kB of the 243 kB of code a visit to `/` loads; the menu library sits in `app` for them)
- [ ] (um5) `bench_table` and the dev table server of `/dev/deal` are one example with one description of a table
- [ ] (um6) The interface measure watches a table through an account of its own, and the boss fight it plays is a real one (`web/bench/lib/table.mjs`, `bridge`)
- [ ] (pc2b) `GET /api/precons` answers without waiting `FRESH_WAIT` for an index rebuild, and precon deck checks (`precon:<code>`) and seat decks use the judgements their precon page keeps (now they judge on every request)
- [ ] (pf2a) Stricter clippy and TypeScript lints for the workspace, with what they find fixed
- [ ] (pf2b) `POST /api/games` and `/api/tutorial` have a limit per account
- [ ] (pf3) The checker's writers run in explicit stages (word, combine, fold), so no late writer misses a fold and an ability's wordings stay bounded
- [ ] (ts1e) The release images build during the batch run, both at once, and `scripts/release.sh` reuses them from the build cache (`docs/deploy.md`)
- [ ] (ts1f) A diff of card files alone runs only the tests that read cards and the modules and fixture decks that name them (`scripts/check.sh`); the verdicts of the other cards are kept already
- [ ] (ts1s) `mtg-cards` builds at a level that costs less than it saves: its library and its unit tests are the longest units of a test build, eight tenths of them code generation at `opt-level = 3` (`docs/testing.md`, Costs)
- [ ] (ts1t) `scripts/slow-tests.txt` is measured on a quiet computer for `mtg-server` and `mtg-protocol`, and what ends within 5 s leaves it
- [ ] (ts1j) The built-in library loads from a build-time snapshot instead of 1.1 s of parsing per process, so nextest with per-test timeouts can replace the run cap
- [ ] (ts1o) `scripts/check.sh all` sets `MTG_FUZZ_GAMES` to the long count and the fuzz binary still ends within the run cap (`docs/testing.md`)
- [ ] (ts1n) `scripts/check.sh` puts `scripts/warm-bin` first in `PATH` and runs `scripts/tests/warm_target.sh`, so a warm worktree needs no prefix
- [ ] (dep) Cargo and web dependencies are current; runs alone between rounds (`docs/agents.md`)
- [ ] (t1b) `pg_card_rules::the_precon_list_and_the_precon_view_follow_the_compiled_rules` is stable under parallel load
- [ ] (t1) The `mtg-cli` `fetch_scryfall` tests are stable under parallel load
- [ ] (rt1n) A 4-seat bot game with 16 Exotic Orchards answers in about 0.1 ms instead of 40 ms, so the smoke gate's 20 s limit holds
- [ ] (cv1) Coverage dashboard in the web over `Library::support`: states, reasons and clause spans per card, ranked by saved-deck demand (`docs/deck-check.md`)

## Product

- [ ] (pg2) Import takes the address of a public Moxfield or Archidekt deck, which the server must fetch (`ImportDialog.tsx`)
- [ ] (us41) The number of a seat's mana counts sources whose mana ability is announced (Vexing Puzzlebox, `ManaShape` announced) where their least is known (`mana_tally.rs`)
- [ ] (us42) Costs that cannot be paid together say so while an X is open and among more than four extra costs too (`CostsOptions.totals`)
- [ ] (us43) The own low pod of a crowded boss table keeps the number of its mana in view while mana floats (`SeatPanel`, `fitRow`)
- [ ] (us34a) Another seat's declared attackers do not stop a seat whose only answer is a draw that waits: 34 of 235 such stops in seeded four-seat games (`windows::verdict`, `draw_answers.rs`)
- [ ] (us35a) On a phone the tile of an opponent and the "+N" of a full row say that a permanent new since your last turn is behind them (`sinceTurn.ts`)
- [ ] (us44) The log says what was counted of a trigger's object in plain words, "toughness of Regisaur Alpha is 4" instead of "of the triggering object" (`Ref::Triggering` in `read/phrase.rs`)
- [ ] (us45) A trigger that "may" have its source do something reads "you may have Goblin Arsonist deal 1 damage", not "you may Goblin Arsonist deals" (the asking card's text)
- [ ] (us46) The end of the game and a player's fall say by whom and by what ("Cy's attack for 24"), not only "ran out of life"
- [ ] (us47) The question whether a commander goes to the command zone says what killed or exiled it
- [ ] (us48) The log says the option chosen or voted for in its words, not "option 2" (`describeChoice`)
- [ ] (us49) An activated ability's "goes on the stack" repeats the line of its activation (`logFold.ts`)
- [ ] (us50) A modal spell of which no mode has a legal target (Destroy Evil) is not offered as castable
- [ ] (us51) The stack chip of an ability with no written text (Mosswort Bridge) says what it does
- [ ] (us52) Tokens alike that enter attacking are asked about together, how many attack whom, instead of one question each (260 for one trigger of Redoubled Stormsinger)
- [ ] (im1) The `mtg-import` fixtures hold real records instead of invented oracle ids and printings; synthetic edge cases stay marked
- [ ] (im2) The MTGO and Arena export parsers are verified against real exports with companions and custom cards (`docs/data-sources.md`)
- [ ] (ai36a) Hard beats Normal by 70% or more in 1v1 and Very Hard beats Hard by 65% or more
- [ ] (ai54a) Very Hard beats main's Very Hard by 62% in 4-player and Commander pods and Hard main's Hard by 58% in 4-player pods, with SPRT significance (`docs/bots.md`)
- [ ] (ai60) The evaluation names the winner of a duel in 65% or more of the positions from turn 12 on, 57% now (`examples/probe`, `brain/eval.rs`)
- [ ] (ai61) The race wins four-seat pods of the duel decks on a live clock too, with the margin that takes (`Deep::doubt`: 46 ± 10% at 1, 56 ± 13% at 2) (`brain/race.rs`)
- [ ] (ai56) Evaluation and rollouts see card selection and non-loyalty abilities (loots, scry, mana sinks, equip) (`brain/eval.rs`, `brain/sim.rs`)
- [ ] (ai64a) The evaluation counts energy, experience counters, emblems, the monarch, the initiative, and cards playable from a graveyard, all 0 now (`examples/eval_blind.rs`, `brain/eval.rs`)
- [ ] (ai64b) A search of the library compares the cheap card that finishes a win or answers a threat, not only the eight dearest (`choices::singles`)
- [ ] (ai64c) Yes or no, cards and options before the seat's own combat are judged by the attack where that gains, settled over 200 Commander pods (`examples/question_bench.rs`, `choices::moment`)
- [ ] (ai64d) Which creature, Treasure or life pays is compared where it matters (`choices::quick_choice` takes `PayChoice::Auto`)
- [ ] (ai58) The ability play reaches SPRT significance against main's brains in Commander pods (`examples/bot_tournament.rs`)
- [ ] (ai59b) A gift to the table is judged with opponents who answer for themselves: Normal and Hard simulate their answers at random, the main cause of `HurtsItself` (`Search::quick` in `brain/sim.rs`)
- [ ] (ai59c) `bot_sense` counts 100 Very Hard pods and 100 Two-Headed Giant games, and Hard keeps `remove_the_leaders_threat` (`brain/suite.rs`)
- [ ] (ai63a) Normal pays for all the levels of a creature although a single one changes nothing (`level_up_with_all_the_mana`, `brain/suite/plays.rs`)
- [ ] (ai63b) A second play is scored at the same horizon as the first (`best_sequence` in `brain/priority.rs`)
- [ ] (ai63c) The colours a payment leaves open for the next spell are weighed (`PayChoice::Auto` in `brain/sim.rs`)
- [ ] (ai63d) Bots discard cards at will and pay to end or ignore an effect where that gains something (`plays` in `brain/priority.rs`)
- [ ] (ai63e) Burn spells in hand count together for a kill, the mana of a counterspell is spent while no opponent can cast what it would stop, and cards are plotted (`examples/gap_positions.rs`)
- [ ] (st1d) `focus` is shown once it is as sure as the other axes: halves of 10 games agree in 64 % (107 of 167), and an axis shows from 5 games on (`GAMES_FOR_A_STYLE`, `docs/player-stats.md`)
- [ ] (ai62a) An attack counts on the trick in hand and on what triggers as creatures attack, for Normal and in simulations (`brain/clash.rs`; `attack_with_the_trick_up`, `attack_for_the_triggers_that_kill` in `brain/suite/clash.rs`)
- [ ] (ai62b) A creature that dies in this combat anyway is sacrificed for a small gain (`sacrifice_what_dies_anyway`)
- [ ] (ai62c) Bots exert, enlist and band (`exert_for_the_second_combat`)
- [ ] (ai62d) The evaluation reads commander damage dealt and taken, and evasion beyond flying in `eval::pressure`
- [ ] (ai62f) `bot_gaps` orders the kinds of overlooked moves with intervals clear of zero, from 400 pods, 200 Two-Headed Giant games and 3000 duels on a large machine, each finding played again by Normal's games (`docs/bots.md`, Overlooked moves)
- [ ] (ai59f) A deck with few early creatures keeps itself alive until its plan comes together: Built From Scratch (C14) and Counter Intelligence (EOC) win pods with equal bots (`examples/bot_sense.rs`, mode `precon`, `DECK`)

## Delves

- [ ] (dl3e) Generation 22 measured over 30 fights in the open cells (Warrens with three heroes, Spire with four and six, Gloamwood with six, Foundry with four) and at a deeper depth
- [ ] (dl3h) The most pressed of two heroes takes less than 60 % of a fight's pressure (`docs/delves.md`, Tuning)
- [ ] (dl3i) The Delves roster shows a Warrens boss's life against two heroes, not only 40 and 15 per hero
- [ ] (dl3j) The balance of the Delves is measured at the windows of a live table, where `delve_sim` asks its seats; the numbers in `docs/delves.md` come from games that ask every seat at every priority
- [ ] (dl4b) Bot allies see their deck list, so they can give up a deck card for an event's cost
- [ ] (dl5) Campfire upgrades put a sticker on a card of the hero's deck for the rest of the run
- [ ] (dl7) The scouts' forecast: background bot fights measure each boss of a new ladder and the ladder shows the win rate
- [ ] (dl8a) Boss brain priorities: focus the biggest threat, punish the healer, break combos
- [ ] (dl8b) Whole runs won in 20 to 35 % at every party size, measured for 1 to 6 heroes and with Very Hard heroes
- [ ] (dl13) A fifth and further themes, each with its own bosses, events, reward pool and look
- [ ] (rw7) The reworked bosses measured at each Heat and depths 0, 3 and 7 with two and four Hard heroes; life and level steps tuned

## Polish

- [ ] (an1) Animations beyond the table feedback (`docs/web.md`)
- [ ] (pp1) A performance profile on real hardware with real card art
- [ ] (p1b) A death re-derives the layers only when an effect reads it (`layers.rs` `leaves_alone`, `crowded_turn.rs`)
- [ ] (lp3) A loop of whole turns (Time Sieve with Thopter Assembly) is offered as a number of turns: a card drawn each turn keeps it from being one now
- [ ] (cf1a) A pass on a board of 80 permanents answers under 250 ms: a batch of 180 events works the layers out after each event, for the control check in combat among others (`bot_campaign 4 100056 --games 1`: 301 ms, `6 100038`: 339 ms)
- [ ] (ts1q) The pass-read games of `mtg-server` (`running/pass_reads.rs`) take back a block a bot cannot pay for, as the `mtg-protocol` games do
