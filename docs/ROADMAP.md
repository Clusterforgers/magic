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

Round 1

- Shorter builds (`Cargo.toml`; first, on a quiet machine): us60c; about 2 h
- On the live server, by the orchestrator, no agent: lv2b, pf4g, a2f, pf1c; about 4 h

Round 2

- A check no longer than its change (`scripts/check.sh`): ts1f; about 4 h

Round 3

- The fourth dungeon (`dungeons/`): r2da-c-e4; about 2 h
- : clsm3; about 1 h

Round 4

- One dev table (`bench_table`, `dev_table`): um5; about 4 h
- What a bot sees on the board (`brain/eval.rs`, two sessions): ai60; about 8 h
- Answers that wait (`mana_kinds.rs`, the precon index, `pass_reads.rs`): cf1a, rt1n, pc2b, ts1q; about 6 h

Round 5

- Combos carried out and stopped (`brain/combo`, `brain/windows.rs`): bc1d, bc1r; about 9 h
- Burn, counterspells and tutors (`brain/priority.rs`, `brain/choices.rs`): ai64b; about 3 h
- The measure watches and fights for real (`web/bench`, two sessions): um6; about 8 h
- Combat among tokens (`forecast.rs`): pf4i, bc1o; about 6 h
- Writers in stages (`mtg-cards/src/compile/read`, one agent alone in that crate, four sessions): pf3; about 16 h

## Checks and builds

- [ ] (us60c) The tests of `mtg-cards` build within 12 GB of address space at the default number of jobs (without incremental compilation LLVM runs out of it at two; one job with `cargo rustc … -- -C codegen-units=256` passes; `docs/testing.md`, Costs)
- [ ] (ts1f) A diff of card files alone runs only the tests that read cards and the modules and fixture decks that name them (`scripts/check.sh`)
- [ ] (ts1q) The pass-read games of `mtg-server` answer through `mtg_testkit`'s `apply_answer`, which takes back a block a bot cannot pay for
- [ ] (ts1t) `scripts/slow-tests.txt` holds only `mtg-server` and `mtg-protocol` tests that take over 5 s on a quiet computer
- [ ] (ts1e) The two images build side by side during the batch run, and `scripts/release.sh` takes them from the build cache (`docs/deploy.md`)
- [ ] (ts1o) `scripts/check.sh all` plays each fuzz campaign with a named longer `MTG_FUZZ_GAMES`, and every shard ends within the run cap (`docs/testing.md`)
- [ ] (ts1n) `scripts/check.sh` puts `scripts/warm-bin` first in `PATH`, so a warm worktree needs no prefix
- [ ] (d1b) A published release builds and rolls out both images from GitHub Actions (`docs/deploy.md`)
- [ ] (dep) Cargo and web dependencies are current, alone between two rounds (`docs/agents.md`)

## Live game

- [ ] (lv2b) The `magic` chart carries the three probes of `docs/deploy.md` (Operations), and `scripts/release.sh` waits as long as the startup probe allows
- [ ] (pf4g) The live database has `wal_buffers` of 64 MB and checkpoints by time (`docs/performance.md`, Game writes), and a week of games logs no `slow append`
- [ ] (a2f) `fetch scryfall --printings` has run on the live database, so the table draws precon art
- [ ] (pf1c) A week of live games has no `slow move` warning (over 250 ms); each stage that causes one is its own line

## Table and prompts

- [ ] (um5) `bench_table` and the dev table server of `/dev/deal` are one example with one description of a table
- [ ] (um6) The interface measure watches a table through an account of its own and plays its boss fight in a real run (`bridge` in `web/bench/lib/table.mjs` goes)
- [ ] (ui84d) The 807 cards of 19,581 whose read sheet still shows a shape by its name in the card files have words (`sheet_steps`, the lines `raw`, which name the shape), the most frequent first: what an effect can't do, stored numbers, copies as they enter, delayed triggers
- [ ] (ui99a) Focus stays near the press after a deck is chosen, a delve goes on or a window of the page closes (`focus lost` in `web/bench/friends.mjs`): after "Choose a deck", Descend and Enter the fight the focus goes to what came in their place, not to the page
- [ ] (ui99b) A target far down the table is reached in under ten keys (`-keys` runs of `web/bench/asked.mjs`): a target of a question is reached in under ten keys on a full table; some take 15 to 22
- [ ] (ui99c) On a phone on its side the strip says the opening and the stack whole (`OpeningStatus`, the chips of the stack): who still decides on a hand and the name of the top spell are whole at 844x390
- [ ] (ui99d) The rules text marks what is still open of a joint question (`DecisionDetail.tsx`, `asker.also`): once a part of a joint question is chosen its clause loses the mark, and the chip of a chosen card says whether it pays or is aimed at
- [ ] (ui99e) The notice of a lost connection covers no pod on a phone at 390x844 and 844x390: the notice stands where no life total or zone is
- [ ] (ui99f) The buttons that put triggers in order are 24 px high with a mouse (`OrderTriggers.tsx`): the up and down buttons are at least 24 by 24 px at 1400x900, and the rows keep their height

## Bots

- [ ] (ai60) The evaluation names the winner of a duel as often as half of twenty playouts do, 77% against 71% (`examples/foresight.rs` from a3740f0c7, `brain/eval.rs`)
- [ ] (bc1d) The seat's own combos win duels on decks that hold them, and `Knobs::combos` is on for that half (rule 122, off now: 123 alone changes next to no game; first to weigh: going off without the seat's own nearness in the evaluation, the pull on tutors and the cards held back; `docs/bots.md`, Known combos)
- [ ] (bt1b) Rules 130 to 136 and 138 to 142 are measured on precons with the cards they are for swapped into each deck, as `WALKERS=<n>` does (exert, flashback, attack triggers that kill, two burn spells, lands held down, effects that end for a payment); one that gains nothing there is deleted, 131 first, which loses at tables of four
- [ ] (bc1q) What a play changes at a table of four is measured and learned on a large machine: 1,000 close decisions by Normal's games in place of 80 by the quick policy (`pairs play pod`, `docs/bots.md`, What a play changes)
- [ ] (bc1r) A bot finishes the known combos it still loses in `combo_drill` (793 of 2,734 won with `normal*1:combos=3`): six that it won without rule 143 (Felidar Guardian with Saheeli Rai stops after two rounds, Retraction Helix with Valley Floodcaller), Underworld Breach with a wheel or Brain Freeze, Displacer Kitten with Teferi, bounce lands with Hullbreaker Horror or Kodama, Dualcaster Mage with Snap, Smothering Tithe with wheels (`brain/combo/rounds.rs`)
- [ ] (ai64b) A search of the library compares the cheap card that finishes a win or answers a threat, not only the eight dearest (`choices::singles`)
- [ ] (bt1j) A table of 19,800 permanents of which thousands change all others is laid in under 1 GB: it takes 6 GB, one note for each effect and permanent (`Held::applied`, `layers.rs`; `crowd_thought normal mixed 19800`)
- [ ] (ai59g) Counter Intelligence (EOC) is read turn by turn as the 41 other precons are, where the card download holds it (`examples/deck_lives`, `docs/bots.md`, Where a deck loses)
- [ ] (bt1k) Hard judges a main-phase play that draws by what the library holds: its simulation runs to the next turn's combat and casts the very cards it drew, so a lucky draw empties The Aetherspark at three of ten tables; the library is redealt and a few draws averaged, as `first_and_more_rolls` does for dice (`unplayed 5000 'hard*1'` with `WHY`; `docs/bots.md`, Errors found in its own games)
- [ ] (bt1o) Four moves of Normal at a table of four that win 14 to 28 games of a hundred more in Normal's own games have a mend that meets its bar: an attack that stays home instead (2600004 57), two creatures in front of the largest attacker (2600022 184), the attackers split otherwise at 7 life (2600021 291), a counter on another own creature (2600009 368) (`docs/bots.md`, Errors found in its own games)
- [ ] (bt1p) Normal fights better at a table of four within 3% of its time: rule 156 and the comparison of attacks and blocks together win 56.0 ± 3.3% and 55.2 ± 3.4% of two times 300 deals of pods and take at least 8.2% more instructions (`normal*1:combat=1,with=156`), each alone is even (`docs/bots.md`, Errors found in its own games)
- [ ] (ai62f) `bot_gaps` orders the kinds of overlooked moves with intervals clear of zero, from 400 pods, 200 Two-Headed Giant games and 3000 duels on a large machine, each finding played again by Normal's games (`docs/bots.md`, Overlooked moves)
- [ ] (ai59c) `bot_sense` counts 100 Very Hard pods and 100 Two-Headed Giant games, and Hard keeps `remove_the_leaders_threat` (`brain/suite.rs`)
- [ ] (ai56) The abilities the unplayed bench never sees used fall below 187 of 889 cards (`examples/unplayed.rs`)
- [ ] (ai36a) The levels of the bots are as far apart as the owner wants: Hard beats Normal by 61.6 ± 3.8 % and Very Hard Hard by 48 ± 7 % in duels now

## Speed

- [ ] (cf1a) No answer of the seeds 100056 (4 seats) and 100038 (6 seats) of `bot_campaign` is `SLOW` (over 250 ms)
- [ ] (rt1n) What lands could produce is worked out once per state, so a four-seat game with 16 Exotic Orchards answers in about 0.1 ms and not 40 (`mana_kinds.rs`)
- [ ] (pc2b) `GET /api/precons` answers from the held index at once while a new one is built, and precon deck checks and seat decks use the kept judgements
- [ ] (pf4i) The forecast of blocks counts a combat without triggers or replacement effects by its sums alone (a third of a playout on token boards, `docs/performance.md`, Playouts)
- [ ] (bc1o) One trigger of each of 3,000 tokens is over in a second: it takes 2.6 s, of which 37% are what the player with priority may do (`prepared::options`), 22% the watch for loops (`Watch::mark`) and 22% the state-based actions (`sba::check`) (`crowd_cost triggers 3000`; `mtg-engine`)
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

## Cards

- [ ] (un33d) Attractions: a database test of the lights a stored deck's Attraction deck plays with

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
- [ ] (ch3) The site has a KLIPY key for production, whose limit fits an evening of several tables (`docs/chat.md`, GIFs)
- [ ] (ch4) A guest who signs in takes their favourite GIFs into the account
- [ ] (ch5) The arrow keys walk the GIFs of the picker, one stop of Tab for each part
- [ ] (ch6) Under reduced motion the picker shows a still picture of a result (the `jpg` of KLIPY's answer) in place of its name
- [ ] (ch7) The search of GIFs offers a few words for a game of Magic ("good game", "nice play", "oops") before anything is typed
