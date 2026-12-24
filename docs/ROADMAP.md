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
- Protocol and server: generated bindings, game actors on a bounded pool that one slow game cannot hold up, sockets, persistence (game log commits that skip the disk wait), views that word each ability once and passes that build none, accounts, lobbies, open games, replays, card images, tournaments (`docs/protocol.md`, `docs/server.md`).
- Choice times: anonymous sums of how long each kind of choice takes per release, printed by `mtg-cli choice-times` (`docs/server.md`).
- Game flow: auto-pass, clocks, yields, stops, Full Control, going back a step, priority by team, team sight.
- Formats: Commander with every partner kind and companion, Two-Headed Giant and N v N teams, Unfinity Attractions and stickers, Unstable Contraptions.
- Manual play: the Commands panel, by-hand clauses, manual actions, fix marks.
- Web: the table with lanes, decision homes, the controls dock, middle bar, card preview inspector, marks for what each card is doing, legible play, feel, reach gate, lobby, deck builder, precons, review screen, Learn course (`docs/web.md`, `docs/ui-design.md`, `docs/tutorial.md`).
- Bots: four levels that never stall a game (`docs/bots.md`).
- Delves: the co-op boss rush with four themes, bosses, relics, rewards, votes, endless descent, leaderboard (`docs/delves.md`).
- Interface measure: 60 flows played on two versions at three sizes, fresh readers, two controls, the live version's baseline (`docs/ui-measure.md`).
- Testing and deployment: scenarios, invariants, fuzz, `scripts/check.sh`, two images, the Helm chart, nightly backups, card jobs under 1 GiB, the profile harness (`docs/testing.md`, `docs/deploy.md`, `docs/performance.md`).

## Live game

- [ ] (d1b) The release script's steps as a GitHub Actions workflow on a published release (`docs/deploy.md`)
- [ ] (lv2a) The engine and the wording check a stop flag in the loops that can run long, so a move the server gives up ends its thread and a bot's search gives its slot back
- [ ] (lv2b) The `magic` chart takes the three probes of `docs/deploy.md`, Operations
- [ ] (lp2a) A loop that makes a permanent each cycle runs thousands of iterations in one shortcut: trigger scan, target lists and state-based actions no longer read every permanent (Kiki-Jiki with Pestermite at four seats: 400 iterations take 2.3 s, shared by target lists 35 %, state-based actions 29 % and the full priority options 15 %)

## Table and prompts

- [ ] (pd1a) Your creatures at four seats of 34 permanents each on 1400x900 are 60 px or more (58 with opponents at the 44 px floor)
- [ ] (a2f) The real database holds every precon printing (`fetch scryfall --printings`), so the table draws precon art
- [ ] (mb5) `/dev/table?cards=real` reads a card fixture of its own, so the asking card's art shows without a running server
- [ ] (rg3) `reach.spec.ts` holds the signed-in pages (Decks, My games, Tournaments, Delves, Settings) on the accounts server
- [ ] (fl1) A payment laid out names a land's other use (an ability of its own) as it does a creature's or a Treasure's, and takes such a source last (`mana_plain.rs`, `PayOptions`, `payText.ts`)
- [ ] (fl2) Scry, surveil, piles and orders share one pair of trays with names; a press sends a card to the other tray, and Confirm says what it does ("Put 2 on top") (`kinds/Scry*.tsx`, `OrderCards.tsx`, `R509BlockPiles.tsx`)
- [ ] (fl3) Equal triggers are one row with a count, and a run shows the outcome of its done triggers (`OrderTriggers.tsx`, `detail/runMemory.ts`)
- [ ] (fl5) The lines for a way to cast and an optional cost name the whole cost ("With kicker {7}{U}{U}"), and a mode that cannot be chosen stands with its reason (`CostsOptions`, `ModeOption`, `announce/`, `ChooseCosts.tsx`, `ChooseMode.tsx`)
- [ ] (ub1) In a library search the number keys pick the numbered card while the search box is empty, or the numbers wait until the box is left (`ChooseCards.tsx`)
- [ ] (ub2) When the response clock runs out on several questions asked as one, all of them are answered at once, not one per clock (`as_one`, `response_clock`)
- [ ] (uw1) What a card asks as it enters (a color, a type, how to pay) and the text of its additional costs have `asking.text` and a clause (`mtg-protocol/src/asking.rs`)
- [ ] (uw2) A trigger to order whose effect the writer lacks shows the effect half of its printed line (`triggers/queue.rs`)
- [ ] (uw3) `rules_words` stays under 100 ms on every card: Yasova Dragonclaw, Thief of Sanity and Eshki, Temur's Roar take 2 to 3 s
- [ ] (pw1) A Playwright spec that plays the flows of the dev table (`/dev/deal`) and asks every decision kind
- [ ] (dm1) A rule that lasts with no words of its own ("In effect now") says what it does, not only its card and until when (Fog, Teferi's Protection)
- [ ] (dm2) The exile dialog groups its cards by the permanent that holds them and by who may play them
- [ ] (dm3) A copy says on the board what the card was printed as; the preview alone says it now
- [ ] (dm4) A counter mark on a card under 60 px keeps a readable word or a sign of its kind, and the kinds folded into "+3" do not read as a bonus to power
- [ ] (dm5) The city's blessing has a word on the board where the seat's chips are cut to their signs
- [ ] (dm6) At 1440x900 with four seats every zone chip of the second seat stays inside its pod (`playtest-fit.spec.ts`)

## Cards

- [ ] (mp4a) The passes of a repeat that discards and then draws for each player ("each player discards their hand, then draws") are two steps for all players, not one player after another (Dark Deal, Incendiary Command, Awaken the Erstwhile, Truce)
- [ ] (mp4b) Under an "exile instead" replacement the passes of a repeat over players move all their cards in one event, as without it
- [ ] (mp4c) Every option and yes-no question has words of its own: "The first option" (Kaya, Fiery Gambit, villainous choices), the empty question of a "you may" that chooses first (World Queller, Dr. Eggman), and a replacement names the card it moves (Library of Leng)
- [ ] (mp5a) A cost's words name each clause once (Jötun Grunt: "from a single graveyard" twice)
- [ ] (mp5b) A blitz or escape cost given to a card with X in its mana cost asks for X (Henzie), as a given flashback cost does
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
- [ ] (pf1c) Live moves stay under `SLOW_MOVE` (250 ms): the `slow move` warnings of a week of live games name the stage of each, and a stage over budget becomes its own line
- [ ] (pf1o) The drafts checker test leaves the slow list: it judges every draft within 60 s in a gate (198 s and 780 CPU-s alone on 4 cores)
- [ ] (pf1p) No ability has over 2,000 wordings, held by the `mtg-cards` example `words_cost` (251 of the 25,897 of the corpus and the drafts have more, Spinal Embrace 717,904): the checker compares the parts of a sentence instead of every sentence
- [ ] (pf1n) Every decision brings its card marks in the commit that brings it, as a priority decision does (`prompt/opening.ts`; now a targets, attackers, blockers, mana or card choice marks in a nested update)
- [ ] (um4) The interface measure plays the keyboard path, a spectator's table, the boss table and Two-Headed Giant (`docs/ui-measure.md`)
- [ ] (um5) `bench_table` and the dev table server of `/dev/deal` are one example with one description of a table
- [ ] (um12) On a phone on its side a pod shows that its graveyard, exile and command zone wait under its fold (`Seats.tsx`; now the cards' tops fade under your pod and nothing shows under an opponent's)
- [ ] (um13) A phone's zone chips and the stack's "+N more" chip have 44 px press areas that touch no neighbour (33 px wide side by side, 40x24 in the strip)
- [ ] (um14) Outside the lessons a phone's table tells once that holding a card shows it and its commands (`fingerHold.ts`)
- [ ] (um15) At 820 px with four seats or a boss the strip's priority line is whole or gone, never cut (`StripMeta`)
- [ ] (um16) The stack lesson walks to its end in `learn-course.spec.ts` every time: a press on a held pass button always shakes the coach card (at the steps `trigger` and `open` a press can stay without an answer)
- [ ] (um17) The paint audit judges the arrows, the step ladder, the response clock, the stack's chips, an eliminated seat, a phased-out card and the marks that move (`web/e2e/paintMarks.ts`)
- [ ] (um18) The "Target" tag of a pod leaves its mana and clock in view (`docs/ui-design.md`)
- [ ] (um19) The attractions and contraptions chips of a seat pod stay inside the pod on the four-seat table (`web/e2e/playtest-fit.spec.ts`).
- [ ] (um20) A blocker's shield, hourglass and rules mark do not overlap over a small picture, two By hand marks do not meet on a tucked card, and the three shield signs look less alike.
- [ ] (pc2a) A precon page opens within 0.5 s on its first request after the compiled rows change: card decisions carry over a compile that leaves a card's rows as they were (now every decision is dropped, and the first page of each precon takes 1 to 6 s)
- [ ] (pc2b) `GET /api/precons` answers without waiting `FRESH_WAIT` for an index rebuild, and precon deck checks (`precon:<code>`) and seat decks use the judgements their precon page keeps (now they judge on every request)
- [ ] (pf2a) Stricter clippy and TypeScript lints for the workspace, with what they find fixed
- [ ] (pf2b) `POST /api/games`, `/api/tutorial` and replay builds have a limit per account, and requests for one replay at once share its build
- [ ] (pf3) The checker's writers run in explicit stages (word, combine, fold), so no late writer misses a fold and an ability's wordings stay bounded
- [ ] (ts1e) The release images build during the batch run, both at once, and `scripts/release.sh` reuses them from the build cache (`docs/deploy.md`)
- [ ] (ts1f) A diff of card files tests only those cards, the modules and fixture decks that name them and a fixed sample (`scripts/check.sh`)
- [ ] (ts1j) The built-in library loads from a build-time snapshot instead of 1.1 s of parsing per process, so nextest with per-test timeouts can replace the run cap
- [ ] (ts1o) `scripts/check.sh all` sets `MTG_FUZZ_GAMES` to the long count and the fuzz binary still ends within the run cap (`docs/testing.md`)
- [ ] (ts1n) `scripts/check.sh` puts `scripts/warm-bin` first in `PATH` and runs `scripts/tests/warm_target.sh`, so a warm worktree needs no prefix
- [ ] (ts1m) A workspace-hack crate (cargo-hakari) fixes dependency features, so `cargo test -p mtg-engine` in a warm worktree compiles nothing
- [ ] (dep) Cargo and web dependencies are current; runs alone between rounds (`docs/agents.md`)
- [ ] (ts1p) `Library::with_drafts` loads drafts on every core, so the `mtg-cli` drafts test ends within 90 s (now 170 s, half of it loading one draft at a time)
- [ ] (t1b) `pg_card_rules::the_precon_list_and_the_precon_view_follow_the_compiled_rules` is stable under parallel load
- [ ] (t1) The `mtg-cli` `fetch_scryfall` tests are stable under parallel load
- [ ] (rt1n) A 4-seat bot game with 16 Exotic Orchards answers in about 0.1 ms instead of 40 ms, so the smoke gate's 20 s limit holds
- [ ] (cv1) Coverage dashboard in the web over `Library::support`: states, reasons and clause spans per card, ranked by saved-deck demand (`docs/deck-check.md`)

## Product

- [ ] (us6) Play on a deck row starts the game against the remembered bots with one press; the choice of opponents stands beside it (flow `deck-play`)
- [ ] (us8) The layout gate (`e2e/layout.spec.ts`) covers the delve invite page (`/delves/join/$code`)
- [ ] (im1) The `mtg-import` fixtures hold real records instead of invented oracle ids and printings; synthetic edge cases stay marked
- [ ] (im2) The MTGO and Arena export parsers are verified against real exports with companions and custom cards (`docs/data-sources.md`)
- [ ] (ai36a) Hard beats Normal by 70% or more in 1v1 and Very Hard beats Hard by 65% or more
- [ ] (ai54a) Very Hard beats main's Very Hard by 62% and Hard main's Hard by 58% in 4-player and Commander pods with SPRT significance (`docs/bots.md`)
- [ ] (ai55) Hard and Very Hard animate a manland before combat (`brain/deep.rs`, `brain/eval.rs`)
- [ ] (ai56) Evaluation and rollouts see card selection and non-loyalty abilities (loots, scry, mana sinks, equip) (`brain/eval.rs`, `brain/sim.rs`)
- [ ] (ai58) The ability play reaches SPRT significance against main's brains in Commander pods (`examples/bot_tournament.rs`)
- [ ] (ai59) A bot picks the modes of a modal spell by the side each mode's target is on (`brain/aim`, `brain/choices.rs`)
- [ ] (ai59a) Normal attacks the open player rather than one whose lone blocker has deathtouch, and double-blocks to kill (`brain/suite.rs`: `swing_at_the_open_player`, `double_block_to_kill`)
- [ ] (ai59b) An ability that guesses (Cursed Scroll's name) or costs a card for a small swing is used only when it gains on average; `bot_sense` counts them as `AbilityForNothing` and `HurtsItself`
- [ ] (ai59c) `bot_sense` counts 100 Very Hard pods and 100 Two-Headed Giant games, and Hard keeps `remove_the_leaders_threat` (`brain/suite.rs`)
- [ ] (ai59d) `bot_sense` also reads a turn's mana spent before the main phase and a draw from an empty library (`sense/read.rs`)
- [ ] (ai59e) Normal attacks an open player with creatures the aimed player's blockers hold off, without losing Commander pods (`bot_sense`: `SparesOpenPlayer`; `walls_elsewhere_do_not_stop_an_attack`; `examples/bot_tournament.rs`)

## Delves

- [ ] (dl3e) Generation 22 measured over 30 fights in the open cells (Warrens with three heroes, Spire with four and six, Gloamwood with six, Foundry with four) and at a deeper depth
- [ ] (dl3h) The most pressed of two heroes takes less than 60 % of a fight's pressure (`docs/delves.md`, Tuning)
- [ ] (dl3i) The Delves roster shows a Warrens boss's life against two heroes, not only 40 and 15 per hero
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
- [ ] (cf1a) A pass on a board of 80 permanents answers under 250 ms: a batch of 180 events works the layers out after each event, for the control check in combat among others (`bot_campaign 4 100056 --games 1`: 301 ms, `6 100038`: 339 ms)
- [ ] (ts1q) The pass-read games of `mtg-server` (`running/pass_reads.rs`) take back a block a bot cannot pay for, as the `mtg-protocol` games do
