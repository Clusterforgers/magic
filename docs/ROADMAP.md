# Roadmap

What is open and in which order; designs live in the other `docs/*.md` files, open card items in `docs/cards-backlog.md`.

An item is one piece of about 15 minutes and one line: the outcome. The commit that finishes it deletes the line, turns a leftover into a new lettered item and, for a new area, adds it under "Done". A claimed item reads `[~]` with its branch, pushed before work starts.

## Status

- Live at https://magic.hivemindcloud.dk (k3s, `docs/deploy.md`); `scripts/release.sh` releases a landed batch.
- Cards: all Commander cards play automatically; `mtg-cli coverage --all` counts them by state.

## Order of work

1. What a table meets comes first: cards friends marked (`mtg-cli fix-marks`), games that ended in `failed` (`docs/deploy.md`, Operations), then the faults judged games find.
2. The interface runs beside it: measured before and after (`docs/ui-measure.md`), merged only when better.
3. Then the bots, then speed; Delves and the rest after.
4. A line gains its place by what a player gets for the work: a card's label alone moves nothing up. A model approves no card.
5. "Next rounds" names the packs: each is about four hours of one agent, and the packs of one round touch no file of each other. The next round is cut from the lines below when one ends.

Rules: structure (how abilities, characteristics, events, costs or views are shaped) runs first and alone. Support is computed, so a card turns Verified without an edit once the engine runs its primitives. A new event, decision or view field comes with its web support in the same piece. A new line names the card, game or measurement that shows it, and what a player gains.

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
- Talk: one chat for players and spectators in the lobby, at the table and on the watch page, with emoji and calls by name, reactions to lines and to the table, bubbles, mutes, and GIFs behind a key with favourites and the last used (`docs/chat.md`).
- Manual play: the Commands panel, by-hand clauses, manual actions, fix marks.
- Web: the table with lanes, decision homes, the controls dock, middle bar, card preview inspector, marks for what each card is doing, a player's pod that names what matters in its piles (`docs/ui-seat.md`), legible play, feel, reach gate, lobby, deck builder, precons, review screen, Learn course, player stats with awards on the end screen (`docs/web.md`, `docs/ui-design.md`, `docs/tutorial.md`, `docs/player-stats.md`).
- Bots: four levels that never stall a game (`docs/bots.md`).
- Delves: the co-op boss rush with four themes, bosses, relics, rewards, votes, endless descent, leaderboard (`docs/delves.md`).
- Interface measure: 153 flows played on two versions at three sizes, fresh readers, two controls, the live version's baseline (`docs/ui-measure.md`).
- Testing and deployment: scenarios, invariants, fuzz, `scripts/check.sh`, two images, the Helm chart, nightly backups, card jobs under 1 GiB, the profile harness (`docs/testing.md`, `docs/deploy.md`, `docs/performance.md`).

## Next rounds

Under way

- closed on a branch beside this one: us80e

Round 1

- Shorter builds (`Cargo.toml`; first, on a quiet machine): ts1s, us60c; about 4 h
- On the live server, by the orchestrator, no agent: lv2b, pf4g, a2f, pf1c; about 4 h

Round 2

- Judged games, round four (`research/`, two agents of 24 games): jg4; about 8 h
- Steps that do nothing (`mtg-testkit/src/smoke.rs`, two sessions): clchecks5; about 8 h
- A check no longer than its change (`scripts/check.sh`): ts1f; about 4 h

Round 3

- What round four found (the engine, by cause, up to three agents): jg5; about 16 h
- The fourth dungeon (`dungeons/`): r2da-c-e4; about 2 h
- Boss decks as printed (the corpus): clx8, dl1; about 2 h
- Loops nobody can end (`loops/watch.rs`): bt-lp1; about 4 h

Round 4

- A fresh blind sample (`research/sample-4.*`): sm4; about 4 h
- Cards known to be wrong that are hardly played (drafts and the engine pieces they lack): kf1; about 5 h
- Leftovers of single cards (`resolve/`, look-at rights): ce9b, clj3e, ce9a, ce9c; about 4 h
- One dev table (`bench_table`, `dev_table`): um5; about 4 h
- What a bot sees on the board (`brain/eval.rs`, two sessions): ai60, bc1c; about 11 h
- Answers that wait (`mana_kinds.rs`, the precon index, `pass_reads.rs`): cf1a, rt1n, pc2b, ts1q; about 6 h
- Replacement effects that do the same (`mtg-engine/src/replace_results.rs`): bc1a; about 2 h

Round 5

- Graveyard, commander damage and evasion (`brain/eval.rs`): ai64a, ai62d; about 5 h
- Attacks (`brain/clash.rs`): ai62a, ai62b; about 5 h
- Combos that need an outlet (`brain/combo`): bc1b, bc1d; about 10 h
- Burn, counterspells and tutors (`brain/priority.rs`, `brain/choices.rs`): ai63e, ai59b, ai64b; about 8 h
- The measure watches and fights for real (`web/bench`, two sessions): um6; about 8 h
- Combat among tokens (`forecast.rs`): pf4i; about 4 h
- Writers in stages (`mtg-cards/src/compile/read`, one agent alone in that crate, four sessions): pf3; about 16 h

## Cards

- [ ] (us80e) A static ability that measures cards in a graveyard (Carrion Grub) is worked out again when a draw changes what those cards measure (`layers::left_by`, `CardDrawn`)
- [ ] (un33d) Attractions: a database test of the lights a stored deck's Attraction deck plays with

## Checks and builds

- [ ] (ts1s) `mtg-cards` builds at the level where build and test time together are least (now `opt-level = 3`, 559 of its 658 s are code generation; `docs/testing.md`, Costs)
- [ ] (us60c) The tests of `mtg-cards` build within 12 GB of address space at the default number of jobs (without incremental compilation LLVM runs out of it at two; one job with `cargo rustc … -- -C codegen-units=256` passes; `docs/testing.md`, Costs)
- [ ] (ts1f) A diff of card files alone runs only the tests that read cards and the modules and fixture decks that name them (`scripts/check.sh`)
- [ ] (ts1q) The pass-read games of `mtg-server` answer through `mtg_testkit`'s `apply_answer`, which takes back a block a bot cannot pay for
- [ ] (ts1t) `scripts/slow-tests.txt` holds only `mtg-server` and `mtg-protocol` tests that take over 5 s on a quiet computer
- [ ] (ts1e) The two images build side by side during the batch run, and `scripts/release.sh` takes them from the build cache (`docs/deploy.md`)
- [ ] (ts1o) `scripts/check.sh all` plays each fuzz campaign with a named longer `MTG_FUZZ_GAMES`, and every shard ends within the run cap (`docs/testing.md`)
- [ ] (ts1n) `scripts/check.sh` puts `scripts/warm-bin` first in `PATH`, so a warm worktree needs no prefix
- [ ] (d1b) A published release builds and rolls out both images from GitHub Actions (`docs/deploy.md`)
- [ ] (dep) Cargo and web dependencies are current, alone between two rounds (`docs/agents.md`)

- [ ] (ui87a) The log and the bar count turns alike: a turn's head in the log names the round the bar names, and in Two-Headed Giant the team
- [ ] (ui87b) "Pay for me" spends the lands whose color the hand does not need: Islands before Plains for a generic cost with a white card in hand, and never a land the spell targets
- [ ] (ui87c) The question to cast a defeated battle names its back face (Awakened Skyclave), and a spell cast for free shows its card
- [ ] (ui87d) A log opened after the game takes the height the window leaves and scrolls back to the first turn it holds
- [ ] (ui87e) The team's incoming damage stands on both pods of a shared life, and the result names a team's fall once
- [ ] (ui87f) The targets of a question to harm list the opponents' permanents before your own lands, each with its owner
- [ ] (ui87g) The life a seat will have after an attack reads as such: "90 → 71" and not "→ 71" before the 90 (`LifeForecast.tsx`)
- [ ] (ui87h) The hourglass by a clock says what a timeout is and what happens without one, at a press or a hover (`BankMark.tsx`)
- [ ] (ui88a) At a boss table on a phone on its side a player's deck list opens in one press from the low pod too; it takes two there, through its list of zones and marks (`SeatPanel.tsx`, `oneRow`)
## Live game

- [ ] (lv2b) The `magic` chart carries the three probes of `docs/deploy.md` (Operations), and `scripts/release.sh` waits as long as the startup probe allows
- [ ] (pf4g) The live database has `wal_buffers` of 64 MB and checkpoints by time (`docs/performance.md`, Game writes), and a week of games logs no `slow append`
- [ ] (a2f) `fetch scryfall --printings` has run on the live database, so the table draws precon art
- [ ] (pf1c) A week of live games has no `slow move` warning (over 250 ms); each stage that causes one is its own line

## Table and prompts

- [ ] (um5) `bench_table` and the dev table server of `/dev/deal` are one example with one description of a table
- [ ] (us80i) No batch names an object its viewer may not see: `hidden_info` is red for a paid cost (seed 62, `removed`) and for counters (seed 63, `object`), and its game of prevention (case 2) regenerates nothing
- [ ] (um6) The interface measure watches a table through an account of its own and plays its boss fight in a real run (`bridge` in `web/bench/lib/table.mjs` goes)
- [ ] (uk1) A legal card carries a ring no other mark, card frame or button shares, and a second sign beside color (the ring has the color of the main button; `cardSize.ts`), judged by `docs/ui-measure.md`
- [ ] (uk2) A player sets the text size of the card preview, the panel and the log
- [ ] (uk4) The builder's search takes typed terms (type, cost, color), and a press on "Did you mean" searches again
- [ ] (us80a) With a stack stop of its own ("when I could answer it"), a seat is asked at its own spell or ability only where something it could do aims at a spell or ability; the owner says whether it is the default
- [ ] (us86a) On its own turn a seat that is away and cannot act shows the others the same as one that can and is waited for (`away.rs`)
- [ ] (us85a) "Pay the rest" lays out only payments the engine takes where a land gives extra mana (`payment.ts`; a boss's Overflowing Mana, 2RR: Path of Ancestry and Jungle Shrine for two each, then a Signet, refused as 5 for 4)
- [ ] (us85b) On a phone on its side the large card preview leaves the other choices of the question free, and a press beside it closes it (the explore question at 844x390)
- [ ] (us85c) At 844x390 a board whose creatures wrap below its edge says how many stand there, as the "+N" of a board upright does
- [ ] (us85d) At 844x390 the panel of whom to attack covers no planeswalker it offers, its list takes one at the first press, and its buttons keep their places from one attacker to the next (`DeclareAttackers.tsx`)
- [ ] (us85e) A split card in the hand shows the cost of each half (Commit // Memory reads 7UUUU)
- [ ] (mb5) `/dev/table?cards=real` reads a card fixture of its own, so the asking card's art shows without a running server
- [ ] (mp4f) The "you may" whose words come from its effects read as a card would say them (Ebony Fly, Soul Echo, Infernal Denizen, Panoptic Mirror, Reversal of Fortune), and the last one without words has them (Zagorka, Mother of Sanctum)
- [ ] (uw2d) The triggers of God-Eternal Kefnet and Ob Nixilis, the Adversary say what they do, and those worded from their effects read as sentences (Celebr-8000, The Dragon-Kami Reborn, Oglor, Plumb the Forbidden)
- [ ] (ui84d) The steps of a read sheet that still show a shape by its name in the card files have words ("spell compare", "gains protection sparing", "separate piles"), and an object only noted is named by what it is

## Bots

- [ ] (ai60) The evaluation names the winner of a duel as often as half of twenty playouts do, 77% against 71% (`examples/foresight.rs` from a3740f0c7, `brain/eval.rs`)
- [ ] (bc1c) The fitted model of who wins reads how near each side is to a combo, and whether a card or mana lacks (`combo::near`)
- [ ] (ai64a) The evaluation counts cards playable from a graveyard, 0 now (`examples/eval_blind.rs`, `brain/eval.rs`)
- [ ] (ai62d) The evaluation reads commander damage dealt and taken (`Rule::Danger` of a3740f0c7, unmeasured) and evasion beyond flying and menace in `eval::pressure`
- [ ] (ai62a) An attack counts on the trick in hand, and on what a trigger kills rather than a flat worth (`brain/clash.rs`; `attack_with_the_trick_up`, `attack_for_the_triggers_that_kill`)
- [ ] (bc1b) A seat whose combo makes endless mana, creatures or cards finds what wins with it: mana abilities take part in a round and an outlet ends it (Basalt Monolith with Rings of Brighthearth; `brain/combo/plan.rs`)
- [ ] (ai62b) A creature that dies in this combat anyway is sacrificed for a small gain (`sacrifice_what_dies_anyway`)
- [ ] (bc1d) The rules on known combos win games in duels and pods on decks that hold them, at under 3% more time an answer, and `Knobs::combos` is on (rules 117 to 123, off now: 45.6 ± 4.2% of duels won; `docs/bots.md`, Known combos)
- [ ] (ai63e) Burn spells in hand count together for a kill, and the mana of a counterspell is spent while no opponent can cast what it would stop (`examples/gap_positions.rs`)
- [ ] (ai59b) Normal's simulations let opponents answer for themselves, not at random (`fair` in `Settings::NORMAL`), at no loss of strength
- [ ] (ai64b) A search of the library compares the cheap card that finishes a win or answers a threat, not only the eight dearest (`choices::singles`)
- [ ] (ai64d) Which creature, Treasure, colour or life pays is compared where it matters (`PayChoice::Auto` in `choices::quick_choice`), with ai63c
- [ ] (ai62f) `bot_gaps` orders the kinds of overlooked moves with intervals clear of zero, from 400 pods, 200 Two-Headed Giant games and 3000 duels on a large machine, each finding played again by Normal's games (`docs/bots.md`, Overlooked moves)
- [ ] (ai59c) `bot_sense` counts 100 Very Hard pods and 100 Two-Headed Giant games, and Hard keeps `remove_the_leaders_threat` (`brain/suite.rs`)
- [ ] (ai56) The abilities the unplayed bench never sees used fall below 187 of 889 cards (`examples/unplayed.rs`)
- [ ] (ai65a) A play that keeps the seat's lands tapped or its next spells unspoken ("your lands don't untap", "you can't cast spells") costs what they would have done (11 cards, `brain/later.rs`)
- [ ] (ai59f) A deck with few early creatures keeps itself alive until its plan comes together: Built From Scratch (C14) and Counter Intelligence (EOC) win pods with equal bots (`examples/bot_sense.rs`, mode `precon`, `DECK`)
- [ ] (ai36a) The levels of the bots are as far apart as the owner wants: Hard beats Normal by 61.6 ± 3.8 % and Very Hard Hard by 48 ± 7 % in duels now
- [ ] (ai62c) Bots exert and enlist where it gains (28 and 4 cards; `exert_for_the_second_combat`)
- [ ] (ai63d) Bots pay to end or ignore an effect where that gains something (16 cards; `plays` in `brain/priority.rs`)

## Speed

- [ ] (cf1a) No answer of the seeds 100056 (4 seats) and 100038 (6 seats) of `bot_campaign` is `SLOW` (over 250 ms)
- [ ] (rt1n) What lands could produce is worked out once per state, so a four-seat game with 16 Exotic Orchards answers in about 0.1 ms and not 40 (`mana_kinds.rs`)
- [ ] (pc2b) `GET /api/precons` answers from the held index at once while a new one is built, and precon deck checks and seat decks use the kept judgements
- [ ] (bc1a) A creature that enters beside four Essence of the Wild is placed in under 100 ms: replacement effects that do the same count as one (`mtg-engine/src/replace_results.rs`; `bot_tournament` mode `combos`, seed 1996239)
- [ ] (pf4i) The forecast of blocks counts a combat without triggers or replacement effects by its sums alone (a third of a playout on token boards, `docs/performance.md`, Playouts)
- [ ] (pf3) The checker's writers run in explicit stages (word, combine, fold): no late writer misses a fold, and an ability's words hang on the ability alone
- [ ] (pf4a) An event runs no whole pass over the layers while an effect counts or picks by other permanents: each effect keeps its set and amount until an event writes what it reads (6 to 8% of a playout on big boards, `docs/performance.md`, Playouts)
- [ ] (pf4e) The set of a static ability that names cards in several zones is kept for the pass like one of permanents (`layers/counts.rs`; four fifths of a pass on the copies board)
- [ ] (pf1p) No ability has over 2,000 wordings, held by a test: the checker compares the parts of a sentence instead of every sentence (251 of 25,897 have more, Spinal Embrace 717,904)
- [ ] (pf4b) The words an ability gets hang on the ability alone, so its stand-ins share them and no first clause takes over 100 ms (`docs/performance.md`, Questions)
- [ ] (pf1o) A change of a writer judges every card within two minutes on 24 cores: no ability takes over a second (`slow-cards` in the folder of the kept verdicts names those over 5 s; `docs/performance.md`, Judging)
- [ ] (lp2a) A loop that makes a permanent each cycle runs thousands of iterations in one shortcut (`LOOP_WORK` stops it after about 400; Kiki-Jiki with Pestermite at four seats is the measure)
- [ ] (pp1) A phone and a laptop of a player are profiled on the live site with real card art, and `docs/performance.md` holds the numbers
- [ ] (pf5a) The header's menus and tooltips load behind the first page (18 of the 250 kB of script a visit to `/` loads)
- [ ] (pf6g) Tokens that are copies of different permanents share what they have alike on the wire (`mtg-protocol/src/alike.rs`; the raid board's largest message, `docs/performance.md`, Move views)

## Delves

- [ ] (pf4d) A paced brain's work (`PACED_WORK`, 1,300 answers a second) is what a live thought plays out now, about 2.5 times as much, and the Delves difficulty is measured with it
- [ ] (dl3j) The balance table of `docs/delves.md` is measured again at the windows of a live table, with the empty cells for Spire and Gloamwood with six heroes and the Foundry with four
- [ ] (rw7) The bosses are measured at Heat 0 to 3 and depths 0, 3 and 7 with two and four Hard heroes, and life and level steps tuned (Heat 1, depth 1 now)
- [ ] (dl8b) Whole runs are won in 20 to 35% at every party size, measured for 1 to 6 Hard heroes
- [ ] (dl5) Campfire upgrades put a sticker on a card of the hero's deck for the rest of the run
- [ ] (dl13) A fifth theme with its own bosses, events, reward pool and look

## Product

- [ ] (pf2b) `POST /api/games` and `/api/tutorial` have a limit per account, and per address for a guest
- [ ] (fb1a) "Take back all marks" also takes back an account's `correct` verdicts, or shows them, so a hostile approval is found as fast as a false report (`card_marks.rs`)
- [ ] (st1d) `focus` shows from as many games on as make it as sure as the other axes (halves of 10 games agree in 64%, of 20 in 81%; all show from 5 on, `GAMES_FOR_A_STYLE`)
- [ ] (pg2) Import takes the address of a public Moxfield or Archidekt deck (`deck_import.rs`, `ImportDialog.tsx`)
- [ ] (im2) The Arena and MTGO parsers are verified against exports of the clients themselves, with a companion; the fixtures come from Moxfield's menu

## Not placed yet

- [ ] (ai66a) Hard and Very Hard with the rules for whom to attack (113 to 116) win over 50% and outlast at 50% or more on the full live clock over 200 and 100 fresh pod deals
- [ ] (ai66b) Normal aims by the chance to win without outlasting fewer opponents (`threat::aim_worth`)
- [ ] (ai66c) Hard and Very Hard counter the leader's bomb and fly over the leader's giants at every budget (`counter_the_leaders_bomb`, `fly_over_the_leaders_giants`, `remove_the_leaders_threat`)
- [ ] (ai66d) Normal casts Blustersquall and uses the +1 of Teyo, Geometric Tactician in a pod again with `Rule::Rivals`, which counts a card given to one opponent for more than its own and the loyalty (`tests/game/unplayed.rs`, parts 9 and 69)
- [ ] (ch3) The site has a KLIPY key for production, whose limit fits an evening of several tables (`docs/chat.md`, GIFs)
- [ ] (ch4) A guest who signs in takes their favourite GIFs into the account
- [ ] (ch5) The arrow keys walk the GIFs of the picker, one stop of Tab for each part
- [ ] (ch6) Under reduced motion the picker shows a still picture of a result (the `jpg` of KLIPY's answer) in place of its name
- [ ] (ch7) The search of GIFs offers a few words for a game of Magic ("good game", "nice play", "oops") before anything is typed
- [ ] (ui84b) An invitation to check cards that was put away stays away on the account's other devices (`mtg.share-away` is kept per browser)
- [ ] (ui84c) A reader who is not sure can say what puzzled them, for the next reader of the card (`read_passes` holds no note)
