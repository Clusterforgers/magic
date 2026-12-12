# Web client

The browser client: game creation, lobby, table, decision prompts and accounts, on the wire contract of [protocol.md](protocol.md) and the transport of [server.md](server.md). The UX principles and design rules are in [ui-design.md](ui-design.md).

## Stack and layout

React, Vite, Tailwind, shadcn/ui on Base UI, TanStack Router and zustand. Commands are in `CLAUDE.md`.

- Pages live in `src/features`, one folder per area; `src/routes` only picks them. The Vite plugin rewrites `routeTree.gen.ts` on `pnpm dev` and `pnpm build`; commit it with the route change.
- `src/net` (REST, socket) and `src/play` (session, store) hold the client. `src/components` has the shell and the pieces pages share; `src/components/ui` is shadcn (`pnpm exec shadcn add <name>`) and is edited to the tokens. `src/protocol` has the ts-rs bindings and the transcripts Rust writes.
- Each page is a chunk of its own (`autoCodeSplitting`), fetched while the pointer rests on a link to it (`routerOptions.ts`, `defaultPreload: 'intent'`). React and the router sit in a `vendor` chunk whose name survives a release (`vite.config.ts`). The build preloads the Latin font from the page and writes a level-9 `.gz` beside each text file for nginx. `bundleBudget.test.ts` holds each chunk to a gzip budget: the entry 70 kB, `vendor` 105 kB, the table 252 kB, any other 52 kB.
- Long lists stay cheap: `DeckRow` is memoised on stable props, and a row off screen is not laid out (`content-visibility: auto`).
- The dev and preview servers proxy `/api` and `/ws` to `MTG_SERVER_URL` (default `http://127.0.0.1:8080`) and keep the browser's `Host`, which the server's Origin check compares with the page's `Origin`.

## Design system and shell

Roles, scales and rules are in [ui-design.md](ui-design.md) (Design system). `src/index.css` holds the tokens as CSS variables that `@theme inline` maps to Tailwind classes; the `dark` class on `<html>` swaps the colours.

- `PageShell width` is one of the page widths of [ui-design.md](ui-design.md) with the gutters and sets no `max-w` of its own (`pageWidths.ts`). Play, Precons, My games and Create are `wide`; the builder is `wider`; Decks, the lobby and game over `page`; sign-in and register `narrow`.
- `Button` `loading` shows a spinner and ignores presses while staying focusable (`aria-disabled`). `Popover` has `keepMounted`. `Sheet` is a non-modal dialog (full width on a phone, 24 rem from `sm`) that only Escape or Close shuts. `Loading` is a polite status at once and the skeleton after 300 ms (`useAfterDelay`). An error is an `Alert` with an icon, a title and a Retry where retrying works.
- Press and hit areas (`src/feel.css`, [ui-design.md](ui-design.md) Feel): every `button` squashes to 0.97 on press and springs back (`--ease-spring`) in the base layer, so a button's own utilities win; `press` adds the colour transitions. `hit-area` grows a control to 44 px under a coarse pointer with an `::after`, never the layout. All of it is motion-safe; `feel.test.tsx` holds it.
- Theme (`hooks/useTheme.ts`): `createThemeStore` keeps `light`, `dark` or `system` in `localStorage` (`theme`), sets the `dark` class and follows `prefers-color-scheme` and other tabs, surviving missing storage or `matchMedia`. A script in `index.html` sets the class before the first paint (`themeScript.test.ts`).
- `components/AppShell` frames every route: a skip button that focuses `main` (a `#main` link would replace a game address's seat token), the header (navigation, `ThemeMenu`, `AccountNav`), `AuthNotice`, `OfflineNotice`, then `main`. The tabs (`components/NavTabs`, `navFit.ts`) keep the first tabs that fit and put the rest under a More menu (priority plus), measured from a hidden copy of the row, so the row never scrolls or cuts a tab. Review cards (`/review?mine=true`) carries a badge of the account's cards waiting for a read (`useToReadCount`), hidden at none.
- `useFullBleed` (`components/appChrome`) draws no header and holds the root to the window with `overflow: hidden` (the game table). `useFitWindow` holds the root to the window so the page scrolls one region inside itself (Play, My games, Precons, Decks, the builder, game over), above a least height (the builder 40 rem, Decks 32 rem) below which the page scrolls.

## Data flow

- `net/api.ts` checks REST bodies at runtime; a failure is an `ApiError` with a code of `crates/mtg-server/src/api.rs` or a local `unknown`, `network` or `bad_response`. `net/parse.ts` `parseFrame` is the only door from the wire (JSON, known `type`, required fields, 1 MiB cap); garbage is a `FrameError`, never a throw.
- The game browser calls of `net/api.ts` reject with a `LobbyError {code, status, retryAfter, issues}`, worded by `describeLobbyError` (`net/lobbyErrors.ts`). `listLobbies(previous)` sends the `ETag` and on a 304 resolves with that very object. A seat token goes in `Authorization: Bearer` beside the session cookie, so a call with no token acts for the signed-in user's own seat.
- `net/socket.ts` `GameSocket` sends `Join` first and once per connection. `net/pacer.ts` holds sends to a burst of 30, then 15 a second; the server allows 40 and 20 and closes a socket over it with 1008.
- `play/view.ts` holds pure ports of `StateView::apply`; unchanged objects, players and zones keep their identity. `play/session.ts` `createSession({game, token, name})` owns the socket, applies the client rule of [protocol.md](protocol.md) and writes the zustand store (`play/store.ts`) that screens read with `useStore(session.store, selector)`.

The session's rules:

- A Snapshot sets the base and `seq`; its log fills what the page lacks (`mergeHistory`), and a `rewound` one replaces what the page holds from the log's first position on. A batch whose `from_seq` is not `seq` (or any batch but the one at 0 while there is no view) sends one Resync; nothing is applied and decisions are ignored until the next Snapshot.
- A `Decision` replaces `pending`. `answer()` sends once per decision id; a Snapshot or a lost connection forgets answered ids, so the server's repeat can be answered.
- `GameOver` sets `result` and makes a later close final. `StaleDecision` and `IllegalAnswer` give a notice and a Resync; an `IllegalAnswer` with `refusal` says why in the card's sentence (`features/table/whyWords.ts`, `refusalNotice`). `BadMessage` and `Internal` only a notice.
- A wrong token is a refused upgrade, which a browser reports as 1006, so the client retries forever.

| Close or message | Socket status |
|---|---|
| 1001, 1006, 1013 and any code not listed below | `reconnecting`: retry after 250 ms doubling to 15 s, less up to 50 % jitter; a Welcome resets it |
| 4000 | `replaced`, no retry; `connect()` takes the seat back |
| 4001 | `stopped`, notice "You were removed from this game." |
| 4002 | `closed`, notice "The host closed this game."; the lobby ended |
| `EndedByAdmin`, 4003 | `closed`, notice "Ended by an admin: <reason>" ("Ended by an admin." without one) as the page title; the session drops the pending decision |
| 1000, 1002, 1007, 1008, 1009; `Error` UnsupportedVersion or UnknownGame | `stopped`, reason in `notice` |
| any close after `GameOver` | `stopped`, no notice |

## Create and game pages

- `/` (`browser/PlayPage`): open games of `GET /api/lobbies` as cards (`OpenGameRows`), Create game and "Join with a code". `useOpenGames` polls 5 s after each answer with the `ETag`, pauses while hidden and keeps stale rows dimmed. `useJoinGame` runs one Join at a time (a guest names itself in `GuestJoinDialog`) and opens `/game/$gameId#seat=n&token=…`. A running game (`LobbyGame.running`) has a Watch link; a game the visitor sits in (`LobbyGame.seated`) comes first with "Your seat" and Open. `ContinueGames` links the signed-in user's running games and lobbies.
- `JoinWithCode` checks the code (8 symbols, any case, spaces and hyphens allowed); a 404 reads "No open game with that code." `/join/$code` (`JoinCodePage`) shows the code as `K7M2-9QXA` with one Join button.
- `/new` (`create/CreateGamePage`, `CreateForm`): format (Commander by default), seat count (2 to `MAX_FORM_SEATS`, 256), name (and deck in a Normal game), house rules and Visibility (`lib/visibility.ts`); the request holds only the creator's seat. `BotsField` sets how many later seats bots play (`botsOf`; a Commander bot takes a playable precon, Verified first, `pickBotPrecons`). `AdvancedOptions` (Normal, no bots) names and decks every seat. `create/form.ts` repeats the server's checks; `create/apiErrors.ts` words every `ApiError` code. The page waits until it knows who is signed in; a signed-in creator's seat is named after the account.
- Teams (`lib/teams.ts`, pure): the one module for team play: a seat's team, label, colour (`team-1` to `team-4`) and members, default teams (`defaultTeams`, as the engine's `Teams::even`), shared turns (`sharesTurn`), the start check (`teamsProblem`), a seat's move (`withSeatTeam`), the lobby's columns (`teamChoices`), the shared life (`lifeHolder`) and the winners (`winningSeats`). `GameModeField` sets `Draft.mode`; `toRequest` adds the default teams.
- House rules (`lib/houseRules.ts`): one `RuleSpec` per rule for the form, the lobby (`LobbyRules`) and the table (`TableRules`). An empty field keeps the format's rule, so the request carries only what was filled in; `describeRules` names the differences. Take-backs (on by default; only off is sent), Blocker timer (off by default), Timers (Relaxed by default, `RuleInput.blank`; Quick and Off sent), Handicaps (`HANDICAP_FIELDS`, life and hand per seat). The Delves form has its own Timers (`CreateDelve.timers`).
- Rules lexicon (`lib/glossary/`): `TERMS` gives every keyword, ability word and rules term a one-line reminder; `glossary.test.ts`, `vocabulary.test.ts` and `engine.test.ts` fail on an engine name, enum variant or common counter kind without words. `KeywordText` marks terms (rules terms only from `MARKED_RULES`) with a popover; `LexiconDialog` is the searchable list.
- Help (`HelpMenu`) opens the lexicon and the table tour ([tutorial.md](tutorial.md), Table tour), which starts once per browser (`table-tour`), never under automation or tests (`TableOptions.tour`).
- `/game/$gameId#seat=<n>&token=<token>` (`game/GameRoute`) reads the fragment from the raw `location.href`. A seat token lives only in the fragment; `SeatLinkRow` prints it only inside a `data-share-link` anchor and `test-utils/leaks.ts` scans for it elsewhere. `lib/invites.ts` keeps the host's links and code in `sessionStorage`.
- `/watch/$gameId` (`game/WatchRoute`, `WatchPage`): a signed-in visitor watches over `/ws/{game}/watch` from seat 0's side with that hand face down (`TableView.spectator`); players see the watcher count (`SpectatorCount`).
- `game/GamePage` makes one session per (game, seat, token) and connects one microtask after mount, so StrictMode opens one socket. Without a seat link a signed-in user's upgrade cookie picks the seat. `game/gameContext` gives `useGame()` and `usePlay(selector)`; `GET /api/games/{id}` is polled every 3 s in the lobby.

| Store | Screen (`connectionOf`, `game/connection.ts`) |
|---|---|
| no seat link and not signed in | `SeatLinkMissing`; no socket |
| `phase` over | `GameOver` |
| `status` replaced or stopped | `ConnectionNotice` with a button to connect again |
| `status` closed | `ConnectionNotice` with Back to Play and Create a game |
| never welcomed | "Connecting to the game…" |
| `reconnecting`, `attempt` below 5 | "Connection lost. Reconnecting… (attempt N)" |
| `reconnecting`, `attempt` 5 or more | "Cannot reach the game" and "Try again now" |
| welcomed | `Lobby` while `phase` is lobby, `GameTable` while playing |

## Lobby

- The `Lobby` message is kept whole as `lobby` and dropped when the connection goes or the game starts. `game/lobbyModel.ts` (pure) makes the rows, the REST lookup standing in before the roster.
- A polite live region announces changes (at most three). `VisibilityToggle` keeps a new value until the lookup agrees (`useVisibility`). From `COMPACT_LIST_FROM_SEATS` (13) the seats scroll in their own box.
- Every named seat shows its deck as name, format and a count of cards played by hand, never a card name (`LobbySeatRow`, `deckWords.ts`).
- Lobby layout: a `wide` page, one column under 1000 px and two from it. Left (`lobby-game`): title, house rules, visibility, the seats on the first screen at 1400 × 900, the invite (`JoinInvite`: link and code, never for a guest), Close or Leave last. Right (`lobby-deck`): "Your deck" and `ReadyBar`, sticky at the bottom on a phone. A tournament match has no player host.
- `DeckChooser` is on until the seat is ready: tabs "Your decks", "Built-in" (Normal) and "Precons", filtered by format. `RandomDeckChoice` offers "Random precon" and "Random from my decks" (by group); `DecksRevealed` tells the chat what was drawn. A listbox (`DeckList`, `DeckOption`, `deckEntries.ts`) with search, filters, "Sort by" (`deckSort.ts`), pictures loaded in view four at a time (`imageQueue.ts`), starred precons (`useFavourites`) and collapsible deck groups (`useDeckGroups`, `lastGroup.ts`); beside it `DeckPreview` with the table's verdict (`useVerdicts`) and "Use this deck".
- List cache (`net/listCache.ts`): decks, groups, starred precons and precons share one stale-while-revalidate query client (reused within ten seconds); a precon list marked `judging` is read again every `JUDGING_RETRY_MS` (5 s). `AppShell` warms them 1.5 s after sign-in (`usePrefetchChooserLists`).
- `features/decks/preview` is the shared deck preview (`DeckPreview` over `previewFromDeck`, `previewFromPrecon`, `previewFromDraft`): commanders, legality, colour identity, support counts, mana curve, type bars and the cards by type.
- `useDeckChoice` sends one `api.chooseDeck` at a time. 422 `deck_blocked` is the one refusal; legality never refuses: the owner sees "Not legal in <format>: ..." (`LegalityWarning`), every seat "Not legal at this table (N)" (`SeatDeck.warnings`).
- `ReadyBar` holds the Ready button (always in the window) and follows the server's roster; a reconnect sends no Ready.
- Teams: `TeamColumns` groups the seats by team; the host's select on any seat and a player's on their own call `PUT /api/games/{id}/seats/{n}/team` through `useTeams`, which holds the new teams until the roster agrees, names what blocks the start (`teamsProblem`) and restores them on a refusal.
- `useLobbyControls` sends one call at a time. Remove is offered on each taken seat but the host's and this tab's. `LobbyQuestion` (`lobbyQuestions.ts`) asks before Close, Leave and Remove with the safe answer first; Close and Leave flash a notice (`lib/flash.ts`) and go to `/`. The lobby shows "signed in as" on account seats (`useSeatAccounts`).

## The table

`features/table/GameTable` takes no props: it reads with `usePlay(selector)` and starts from `TableOptionsContext` (`mode`, `focus`, `effects`, `effectsSlow`, `cues`, `viewport`; set only by the dev route and tests). The table is exactly the window high and never scrolls the page.

Teams (`table/teamLife.ts`, `useSeatTeam`, over the view's `house_rules.teams`): in Two-Headed Giant the active player's teammate shares the turn (`isActiveSeat`, `isYourTurn`, the sorcery window, the pass words, the turn cue; "Ann and Bo's turn", `turnTeammate`) and the team holds priority together (`PriorityView.team`, `priorityHolders`, `holdsPriority`). `SeatPanel` and `SeatTile` add `TeamBadge` and `data-team`, and the team's first seat shows the shared life (`data-shared-life`). A hand the view lists of another seat (a teammate's under `team_hands`, any under open hands; `shownHandOf`) is a Hand chip opening `ZoneDialog` zone `hand`, never playable. A board without a pod (a Delves hero's frame, a phone's board under a tile) carries the same zone chips at its top (`BoardZones`).

### Regions and breakpoints

`TableGrid` is one grid in a root that clips (`h-dvh overflow-hidden`). Each region is a cell with `min-height: 0` (`data-area`); a zone that cannot fit scrolls inside itself with an edge fade (`fade-scroll`, `useEdgeFade`). The notices (`data-slot="table-notices"`) float under the top bar.

| Region | Content | Size |
|---|---|---|
| bar | home, turn badge, the side sheet's button (S, XS), table menu | 44 px; 32 px on a phone on its side |
| shared | one status line: stack chips, the waiting line, priority, the combat key, the ticker | `STRIP_PX` 36; `STRIP_PHONE_PX` 28 |
| own | your pod and battlefield | the board split |
| hand | your hand | `HAND_CLAMP` `clamp(104px, 16dvh, 200px)`, grown for extra rows up to 23 dvh; on a phone lowered toward the peek row `HAND_PEEK_PX` (56) so the boards keep `PHONE_BOARDS_PX` (360), the cards sinking under its edge (`phoneHandPx`, `handSink`) |
| controls | Stops, take-backs, the passing line, the decision, the pass buttons | bottom right, 30 % of the main area between 288 and 480 px; a phone's decision bar `DECISION_BAR_PX` 164 |
| side | Commands, Log, Chat, Stack | by breakpoint |

| Breakpoint | Width | Side area |
|---|---|---|
| XS | under 640 | a sheet from the top bar; the phone layout |
| S | 640 to 1023 | a sheet from the top bar |
| M | 1024 to 1279 | a 44 px rail; a tab opens a 320 px panel over the table |
| L, XL | 1280 up | a column of 18 % of the width, 272 to 304 px, or the rail where the viewer folded it (`sideFold.ts`, `mtg.side`) |

- `layout.ts` (pure) holds the sizes: `regionSizes`, `sidePanelRows`, the grid templates (`gridRows`, `gridColumns`, `mainColumns`; `layoutRegions.test.ts`), `chooseMode`, `arrangeSeats` and `planTable`.
- Mode: grid for 2 to 4 seats unless a board column would be under 280 px (`gridColumnWidth`), else focus; the menu overrides it. Seats are unlimited: compact cards from `COMPACT_FROM_SEATS` (8). Focus draws a tile per opponent and one large board that follows the turn until a tile is chosen, cross-fading (`FocusBoard`, `useBoardFade`).
- Seats (`SeatPlan.shape`): `duel` is a wide board beside a pod column (`podColumnPx`); `columns` (3 or 4 seats) put a three-line pod over each framed board (`pod-head`, `pod-zones`, `pod-mana`) at the one card size the tightest board allows (`gridCard.ts`), a seat that left a thin strip (`left-strip`); `focus` is the tile strip over one board. On a phone a pod is its name line over one sideways-scrolling row of figures (`oneRow`).
- Lands fold (`landFold.ts`, `LandSummary`, `landPrefs.ts`; `TableOptions.foldLands`): every grid and phone board carries the lands chip ("Lands 7", tapped count, "Hide lands"); the menu's "Show lands" (`mtg.lands`, `LandsShownContext`) turns every board. A desktop grid shows lands, a phone folds them, as does a grid of more opponents than one row of frames (`crowdFoldsLands`). Such a grid, or frames under `WRAPPED_POD_FRAME_PX` (260), keeps each opponent's pod to one line (`gridPodsOneRow`, `pod-figures`). A folded lands lane opens for its chip or a prompt beyond priority that marks a land (`promptKey`); `useBoardSplit` counts no folded lands. A grid's cards are 0.85 of yours (`GRID_THEIR_SCALE`).
- Enlarged board (`boardZoom.tsx`): a grid opponent's enlarge button draws that seat alone over the opponents' row; the button, Escape, a press outside or a decision other than priority closes it.
- Pods (`SeatPanel`, `SeatTile`, `PodParts`, `podFigures.ts`): name and seat colour (`seatHue`), life largest (red at 5 or less), floating pool (`POOL_PILL`), untapped sources by colour (`UntappedSources`), zone chips, clocks (`BankMark`, `TurnTimeMark`). Every row is one line of fixed height scrolling sideways (`POD_LINE`), so nothing that changes moves a row. Emblems are effect chips (`commandCardsOf`). `data-state` lists `active` and `priority`: the active seat has a 3 px inner edge (`ACTIVE_EDGE`, `your-turn-cue` for yours), a priority holder without the turn a `PriorityDot`.
- Seat corner (`SeatCorner`, `ZonePicture`, `cornerFit.ts`, `podRoom.ts`): in a pod column the commanders, graveyard and exile are pictures sized to the column. The column is 168 px up to a 1920x1080 main area and grows in 4 px steps to 1.5 times (`podColumnPx`), the pod drawn `podScale` times as large (CSS `zoom`). `planPod` (pure) picks the pod's rows from the column's height alone: `roomy` (from 248 px) with pictures and a chips row, `snug` (from 210) keeping the mana block, `tight` (from 196) folding mana and chips into one row (`pod-more`), `cramped` with chips only (`POD_CRAMPED_PX`). A note (a mulligan, a loss, a boss phase) gets `POD_NOTE_PX`. One-line pods, tiles and phones keep chips.
- Commander (`commander.ts`, `CommanderChips`, `commanderLog.ts`): a pod draws its commanders in its corner; yours wait at the head of the hand dock (`commandersInHand`) with the tax and are cast from there. A line pod's tax and damage chips never shrink and write their short form ("+4", "Tymna 6/21"; `briefName`) in a pod under 28 rem. Commander damage is a chip per commander ("Atraxa 14/21") toned against `commander_lethal`. The log names commander damage, returns and the loss.
- Satchel (`satchelInHand`, `ZoneButton` zone `satchel`): a Delves hero's earned cards (`PlayerView.satchel`) are a pod chip and wait at the head of the hand dock after the commanders.
- Contraptions: a Contraption deck is a pod chip after the Attraction deck; an assembled Contraption carries "Sprocket N" (`statusChips`).
- Text face (Text only, or while a picture loads): counters, loyalty, defense and state as chips (`counterLabels`, `statCounterOf`, `statusChips`), keywords as text (`keywordLine`); a phased-out permanent is ghosted (`data-phased-out`). Under `NARROW_PX` (76) a face is one name line and icon marks (`narrowMarks.tsx`, `turnedMarks`).
- Shared strip (`SharedStrip`): one status line of fixed height in every prompt and between prompts: the stack chips, the status (the waiting line `waitingOn`/`waitingText`, `NothingToDoBanner`, the rewound note, `WorkingMark`) and the ticker; priority and the combat key share its end (`strip-meta`). It holds no question or answer ([Prompts](#prompts)). At a table of three or more each seat the server waits for wears `WaitingMark`. On a phone an empty strip is a line in the phase's colour; during the opening hands `OpeningStatus` is one line in it.
- Controls dock (`ControlsDock`): the foot is the decision's sentence over the pass buttons (portaled into `pass-slot` by `InControlsDock`), primary bottom right. The head (`dock-upper`) is one quiet line: Stops (`StopsDock`) at the right edge, and `TakeBackControls`, `GoBackControl` and `YieldIndicator` to its left; it never wraps for a button. The dock has one form and measures nothing to fold. Its cell keeps the hand row's height and the body (`dock-body`) fills it; the body grows upwards over your board's corner, to 70 dvh, only when a decision needs more, and your board keeps that corner free (`dockNotch.ts`, `DOCK_DECISION_PX`). A phone's dock is `useCompactDock`: one line, the decision, the pass buttons. At most five controls, each 32 px or more, 44 under a coarse pointer (`ControlsDockSizes.test.tsx`).
- Hand dock (`HandDock`, `HandFan`, `handFit.ts`): whole cards in one row down to `HAND_FLOOR_PX` (68), then two or three rows of heads (`handLayout`), the dock growing to 23 dvh and changing rows only at a settle point (`settleNeed`: the next step or a new window size), so a draw within a step keeps its height. A one-row hand lies in an arc (`fanPlace`, at most 6°, `FAN_TILT_PX` 3). A hovered or focused card rises (`HAND_LIFT`); the hand is one tab stop. The head (commanders, Satchel, top card; `dockLayouts`) never takes the hand's last whole card. While a decision picks among the hand (`usePickAmong`) the hand is laid out first. A vertical wheel scrolls a line sideways (`useWheelSideways`).
- Hand order (`handOrder.ts`, `useHandOrder`): the viewer's own; "As drawn", "Mana value" or "By type" (`HandOrderMenu`, `UserPrefs.hand_sort`; `localStorage` for a guest); a drag or Alt with an arrow makes it Custom, kept per game in `sessionStorage` (`mergeCustom`).
- Drag to play (`handDrag.ts`, `useCardDrops`): a card carried above the dock's top edge and 40 px up (`PLAY_RISE_PX`, `dragZone`) plays a land or casts the spell on the drop, never an ability; below that the drag reorders. The board shows a dashed target (`hand-play-target`) and the card "Release to play" or "Release to cast"; a card a drop cannot play shows its reason and glides back. A finger drags after a 250 ms hold. Nothing is sent before the drop.
- Ability-only hand cards (`abilityOnlyCues`, `AbilityCue`): a card that cannot be cast now but has a play of its own (cycling, channel, ninjutsu, suspend) wears a dashed ring (`ABILITY_ONLY`) and names the play on its foot ("Plainscycling {2}").
- Side area (`SideTabs`, `sideState`): Commands (a seat only), Log, Chat and Stack with unseen counts; the column opens on the Log during play. The log (`LogPanel`, `logFold.ts`) folds a round's passes into one line, drops priority grants and empty steps, and stresses an ability the game could not run and a due by-hand line. Departed cards keep their names (`play/rememberNames.ts`). Log, ticker and preview speak in second person (`speech.ts`).
- Top bar and menu (`TopBar`, `TableMenu`): the turn badge is a heading naming the round (`TurnView.round`); in a narrow bar the round and step shrink before whose turn (`badgeParts`). The menu has Layout, Theme, Card images, Hand order, Decks and Concede (`ConcedeDialog`).
- Opening hands: while `view.stage` is `Mulligan`, `OpeningStatus` lists every seat's progress (`PlayerView.mulligan`). Off a phone the Mulligan decision floats in a centre panel at every table (`useOpeningOverlay`, `openingCardPx`): one row of 64 to 180 px cards, Keep and Mulligan, every seat's status, sized from the table between top bar and hand dock (`openingPlace`) and clear of your pod (`OWN_POD_REACH_PX`); under `OPENING_ROOM_LEAST_PX` it stands over the opponents full width. Only the opponents dim (`opening-scrim`); the hand dock hides its copy (`useOpeningInOverlay`). A phone keeps the hand in the dock and Keep and Mulligan in the bar.
- Your turn: `useTurnTitle` prefixes the tab title "Your turn · " and, while the tab is hidden and a decision waits, alternates it with "● Your move".
- Game over (`game/GameOver`): a picture by ending (`endKind`), the winner's burst (`WinBurst`) or a banner (`WinnerBanner`), the sentence of `describeResult`, and each seat led by its commander's art (`SeatFace`); a team result names its members. A seat that leaves a running game concedes. Ways on: "Create another game", "Look at the table and log" (`ReviewBar`), "Back to Play", "My games".
- Battlefield (`Battlefield`, `CardRow`, `CardStack`): a board draws its lane fit ([Fit and grouping](#fit-and-grouping)), each lane on a faint ground (`bg-lane`, `data-lane`). A closed stack opens in place on click, Enter or Space. A tapped card lies on its side in an upright box (`data-turned`). Card text is 12 px or more (`MIN_TEXT_REM`).
- Board split (`boardSplit.ts`, `useBoardSplit`): `splitBoards` takes the largest card at which your lanes and every opponent's at `THEIR_SCALE` (0.8) of it fit, each row keeping `MIN_ROW_SHARE`; your row keeps a snug pod's height (`ownPodFloor`) and, at a grid, your creatures at `OWN_CROWD_PX` (60) first; the opponents' row keeps a pod column and a row of cards (`BOARD_KEEP_PX`). The opponents' row keeps what their boards need at the rung they draw (`rungAtMost`) and your cards grow into the rest; at a grid under `OWN_COMFORT_PX` (90) their boards step one rung down where that lifts your creatures to it. The split settles in one pass (`useTheirHead`, `tableSettles.test.ts`); `gridRows` writes it as `fr` weights. 40 permanents a seat fit a duel from 1024x768 (`rowStacks.test.ts`).
- Rendering: a `Card` reads only its own object and combat role and is `memo`; tapping one permanent redraws that card alone (`perf.test.tsx`).
- Preview: hover and focus show a card large; a click that only looks pins it until Escape, Close, a second click or a press outside (`usePreviewDismiss`). `previewFit` sizes it (under `PANEL_ALLOWED_FROM_PX`, 1280, at most `PANEL_SHARE` of the width) and `fitClear` (`previewClear.ts`) places it clear of the ranked `data-keep-clear` marks (`keepClear.ts`: answers, the hand dock, text, soft) and board cards, measured again as marks come and go (`useKeepClear`). A pinned panel over cards narrows those boards (`previewReserve.ts`, `boardInset`). It never scrolls sideways (`PreviewWrap.test.tsx`). "Modified by" lists `ObjectView.modifiers` (`PreviewModifiers.tsx`), a line pointing at its source on the table (`useSourceLit`).
- Hooks for tests: cards carry `data-object-id`, pods `data-seat`, regions `data-region` and cells `data-area`.

### Card images

- `features/cards/images.ts` (pure): `cardImageUrl(source, face, size)` builds the server's picture URL ([server.md](server.md), Pictures) from a printing id, else the oracle id, or a token's description; `imageSourceOf`, `showsBack`, `imageSizeFor(width)`.
- `CardImage` is a lazy `<img>` in the card's 5:7 box over a skeleton; an error keeps the skeleton and retries after 5 minutes (a token's holds for the session, `missKey`); a missing printing falls back to the card (`cardImageFallbackUrl`). A face-down card draws `CardBack`.
- `CardFace` draws state as layers off the art (`CardOverlay.tsx`): a foot stack (damage, counters, grant marks, attached-to marks) and a head stack (by-hand mark, sickness, combat role, the prompt's note, identity marks); power and toughness where they differ from print (`statBadge`, `printed.ts`). Under `MARKS_MIN_PX` (35) a face draws no marks.
- Prefetch (`prefetch.ts`, `useDeckPrefetch.ts`): the pictures of `DeckPictures` load ahead at idle moments, two at a time, in every size the table drew (`noteDrawnSize`); none with "Text only", Save-Data or 2G. The server lists a seat's own deck whole but of another seat only what the table shows ([protocol.md](protocol.md), Visibility), so another full list loads only where it is public (an unchanged precon, "Open decks").
- Deck lists (`DeckListDialog.tsx`, `deckLists.ts`, `PlayState.deckLists`): a library chip opens the decklist the viewer may see (its own, a public one, its commander's tokens) grouped in table order with pictures; the menu's Decks opens the same.
- The preview (`PreviewCard`) always asks `normal`.
- Reveal and Note (`revealed.ts`, `HandMarks.tsx`, `RevealedChip.tsx`): `revealed_hand` and `revealed_top` are an eye chip; a revealed card carries "Revealed", `ObjectView.note` a `card-hand-note` mark.
- Top of your library (`LibraryTopChip.tsx`): your first `known_top` card is a chip and stands at the head of the hand dock marked "Top", playable like a hand card.
- Companion (`companion.ts`, `CompanionChip.tsx`, `prompt/BringCompanion.tsx`): a pod chip; the Priority prompt offers "Bring <name> to hand ({3})" while `PriorityOptions.companion` is set.
- Player counters and effects (`playerCounters.ts`, `PlayerCounterChips.tsx`, `playerEffects.ts`, `PlayerEffectChips.tsx`): a chip per counter kind and per emblem or rule on the player (`PlayerView.effects`), with its source (`PlayerView.sources`).
- Outside the table a card picture shows large on hover (`HoverPicture`, `hoverPreview.ts`, `hoverFit`); a deck preview card opens large on a click (`CardZoom`).
- Symbols in sentences (`SymbolText.tsx`, `symbolPieces`): a line with braces (`{5}{U}`, `{X}`, `{T}`) draws each as `ManaMark` or `TapMark`, sized in em, the printed symbol kept `sr-only`; used by the preview's reason, the blocked tell, the log, the ticker, the decision sentence (`LiveText`), option, mode and ability labels, the attack cost line, tax chips, effect tooltips and the server notice. `RulesText` draws the same marks.
- Card preview (`CardPreview`, `PreviewParts.tsx`, `inspect.ts`, `RulesText`, `rulesText.ts`): the picture alone in its column, each fact said once.
  - Layout: hovered, the text under the picture; pinned on a wide window, the text in a scrolling column beside it (`roomyFit`, `INFO_COLUMN_PX`, `INFO_SHARE`).
  - Head: name, type line and cost; the reason a card cannot be used; the face switch; a stack entry's summary.
  - State (`stateFacts`): what the printed card does not show (size changes, loyalty, counters, `statusWords`), then "Costs now", "Taps for" and a "Combat" group.
  - Rules (`rulesOf`): the oracle text line by line with mana discs, target phrases and costs marked; an ability offered now is marked "Can activate now" on its line, a clause played by hand with the by-hand edge.
  - Keywords (`keywordNotes`): each keyword once with its reminder; then "Modified by", "Attached", and the card's zone, controller and support mark.
- "Card images" (On or Text only, `imageSetting.ts`) and "Show lands" (`landPrefs.ts`) are kept per viewer in `localStorage`.

### Manual menu

- The default way to act by hand is the Commands panel ([ui-design.md](ui-design.md#manual-commands-panel), `features/table/manual/panel/`); the card menu is the shortcut for one card. `LookTopBody` and `TutorBody` load apart from the table chunk.
- The panel opens with "To do by hand" (`DueGroup.tsx`) while the seat has due lines (`PlayState.dueLines`, `dueLinesAfter`); a pass or Done clears them. The response clock stands sticky at its top (`PanelClock`).
- Pure helpers in `panel/`: `roll.ts`, `arrange.ts` (`pendingLook`), `tutor.ts`, `customToken.ts` (`CreateToken`, `CopyToken`) and `lifeRun.ts` (`QUIET_MS` 600, `UNDO_MS` 8000). Mana in Make starts on the commander's first colour (`startMana`).
- Every `Card` opens its manual menu on a right click, a long press (`LONG_PRESS_MS`, 500), `m`, the Menu key or Shift+F10 (`useManualMenu`, `menuStore`, `ManualMenuHost`); a watcher has none. A card with a printed identity ends with Report ("Mark as broken", `fixMark.ts`).
- `offers.ts` (pure): `manualMenu` lists Move to, Counters, Tap, Attach, Effects, Show, Control and Commands panel, each an action or a form (`Ask`); `buildAction` holds forms to the protocol's limits. Any seat's card in sight has the menu; `hiddenCard` (`hidden.ts`) marks what the seat may not see, which offers a note only. Show, Sacrifice and summoning sickness stay with the seat's own cards.
- The menu is a `role="menu"`; a form is a labelled `dialog`; at 640 px and under a bottom sheet (`usePlaced`). A choice sends `ClientMessage::Manual` and answers no decision; the menu shows "Sending: …" until the server answers. `play/manualLedger.ts` matches the server's batch or `Error` to the action; `useManualSender` keeps a row's newest line.
- The panel's Card group (`panel/CardGroup.tsx`, `cardCommands.ts`, `pick.ts`) acts on the picked card (`idle`, `armed`, `picked`; `PickBanner`, a dashed `data-picked` outline); `commandsFor` builds its rows from `manualMenu`.
- A card with `ObjectView.manual` (Partial or Manual) shows its clauses wherever it is read, so a player is never surprised that a rule is not enforced:
  - The face carries the by-hand mark (`ByHandMark`, `support-manual`); a press or `h` on the focused card opens the list (`manual/ByHandPanel.tsx`, `ByHandList`) without pinning the preview. A picture carries it at the head corner, a text face among its art chips, and a compact text face in its bottom left corner (`spot="foot"`, above a land's mana strip), so the middle of a small card is the card's to press.
  - The log quotes the clauses (`byHandLine`, cut at 160 characters) when the card is cast, resolves, is played or enters.
  - Line marks (`lib/lineMarks.ts`): the previews and the by-hand dialog mark each line of a `Partial` card "Runs automatically" or "You do this by hand"; `Verified`, `Read` and `Forge` cards have none, a `Manual` card one sentence.
- A card with `ObjectView.read` carries the read mark (`ReadMark`, `support-read`); a Forge translation shows "From Forge" (`support-forge`); the words are in `lib/toRead.ts`.
- The log tells each manual action as one line with "(by hand)" (`describeManual`, `manualRun`), names another seat's card by owner (`EventNames.owner`), and tells a hidden move by `HiddenEvent::ManualMove`.

## Fit and grouping

`features/table/fit.ts` and `group.ts` are pure (no DOM, no store) and decide how big a zone's cards are and which permanents share a box.

- `fitRows(box, groups, limits)`: each group is a row with its stacks and card shape (`aspect` 7/5; `scale` 1, or `LAND_SCALE` 0.8). It answers with the largest width from 112 px down to the 44 px floor at which every row wraps inside the box; a bigger box never gives a smaller card.
- Whole pixels: boxes and card sizes are rounded and components draw exactly those sizes; every stack takes one box, tapped or not (`FIT_LIMITS`). When the floor does not fit, `scrolls` is true and `hidden` counts the stacks cut off (the "+N" of the edge fade).
- `groupPermanents(permanents, { groupOthers })` merges permanents equal in everything a face shows into a `Stack` (`key`, `count`, `members`). Tapped and untapped never share. Lands and tokens always merge, other cards only with `groupOthers`, set when the fit is under `GROUP_OTHERS_BELOW` (64 px). A permanent in combat never merges.
- Stacks keep the order of their first member. A merged stack's key is its face and a lone card's its id, so joins and leaves change no other stack's key, count or place. `expandStack` returns the members.
- Attachments: an attachment whose host is on the battlefield takes no box; it is tucked behind its host (`tuckedOf`: Auras, Equipment, Fortifications), and `LaneCounts.tucked` gives `fitLanes` the deepest tuck of each lane (`tuckOf`).
- Use: `battlefieldStacks` (`rowStacks.ts`) groups a seat's rows once per view, both ways. `layoutSeat` fits the measured content box (`useContentBox`) with `fitLanes`, merging every identical card under `GROUP_OTHERS_BELOW`. `Battlefield` writes `--card-w`, `--card-h` and each lane's width; a face is whole from 76 px. `fitPerf.test.ts` holds the cost for 6 and 12 seats.
- `fitLanes(box, counts, facing, limits)` (`laneFit.ts`, pure): lanes are lands, creatures and other permanents (`rowOf`), stacked in bands of shape `one`, `two` or `three` from the middle of the table outwards. Creatures take the card width, the others 0.8 of it (`scaleOf`); a band may fan its lands (`fanLane`) where that is lower. A binary search over `LANE_LIMITS` (224 px to 44) finds each shape's largest card; the largest wins, ties to `two`, then `one`. Without a fit at the floor the lowest shape scrolls, creatures first.

## Holding still

The table moves only when a change needs a new layout, and then in one step.

- Card size (`holdFit.ts`, pure): a board steps between the rungs of `CARD_RUNGS` (224 px down to 44, each about 8 % under the last). `fitHeld` keeps the width and shape the board drew last (`FitHold`, kept by `Battlefield`) while they fit; it steps down to the largest rung that fits as soon as they do not, and up only when a fresh fit is `GROW_SHARE` (15 %) larger and that larger rung still holds one permanent more in every lane, so one permanent more or less never flips a size back and forth.
- Bands (`holdBands`, `heldBands`): while the card width and shape hold, each band keeps the most height it was drawn at (`BandHold`, a band that emptied keeping its room in its place), so a line that empties or a pile that shortens moves no lane beyond it, an opponent's lanes above the middle of the table included; a size step, a new shape, a scrolling board or held heights over the box start afresh (`bandHold.test.ts`).
- The lane of other permanents stands at the band's right and runs from its own right edge (`CardRow` `fromRight`, the arrow keys mirrored), so a new artifact joins at its left and the cards already there stay in place (`otherLane.test.tsx`).
- Board split: `holdSplit` keeps the rows `useBoardSplit` drew while the room is the same and both rows still fit their boards at the floor, unless a fresh split gives a board a card `GROW_SHARE` larger even with one permanent more in every lane; where neither has a fit, held rows stay while the fresh split lies within `SPLIT_DRIFT_SHARE` (8 %) of the room of them. Rows split for another head of the opponents' area (before the pods were measured) are not held, and a head measured anew fits every board afresh (`noteResize`), so a table opens with the split and the card sizes a resize gives it and no room is left over the opponents' boards. Boss mode does the same with its three rows (`holdBoss`).
- Pod lift (`podLift`, `POD_LIFT_VARS`): `TableGrid` writes the lift as custom properties and your pod column (`SeatArea` `liftPod`, off a boss fight and a phone) takes them as negative margins: the strip's row and the gap above your board, or the strip under your board while a choice overlay is open, so the pod's box is the same in both. The strip's section lets presses through outside its sheet; the opening scrim is cut around the corner and a foot scrim dims it under a choice overlay. A pod column's lands chip reads "Lands 7" open or folded.
- Pods hold still: a pod's rows have fixed heights and never wrap, a panel's rows and pictures follow from its column's height alone (`planPod`), and a pod column draws no scrollbar, so mana, taps, clocks, chips and the board's card size change no pod box. `e2e/pod-stable.spec.ts` samples every pod, row, zone picture and tile each frame for seconds at device pixel ratios 1, 1.25, 1.5, 2 and 3, across a resize and back, and through the layout script.
- Decision homes hold still: the strip, the dock, the phone's bar and the side column keep their boxes in every prompt, so no board moves (`sheetClear.test.ts`: every layout from a duel to the boss with six heroes and the phone; `e2e/decision-home.spec.ts` measures it). Only a phone's payment sheet and a window lie over the table.
- Slides (`useFlip.ts`): a card a redraw puts elsewhere (a neighbour left, a lane wrapped, a size step) slides in `FLIP_MS` (220 ms) on the Web Animations API from where it stood inside the list just before the redraw (read during the render), so a move of the whole list or a table that settled after the last draw slides nothing and a pressed card never runs from under the pointer; nothing waits for it, and under reduced motion it stands at once.
- Measure: `/dev/table?script=layout` steps through thirty states of `dev/layoutScript.ts` (`window.__tableScript.go(i)`); `node scripts/layout-jumps.mjs --base <dev server>` counts, per table and window size, the boxes of the hand dock, the strip, the board rows, each board and the first card of each lane that move more than 4 px from one state to the next (the sheet apart). `layoutJumps.test.ts` holds the split and the card sizes of the script under a budget.

## Prompts

`features/table/prompt/` answers the decision this seat faces; the rules are in [ui-design.md](ui-design.md) (Decisions).

- `PromptHost` renders `PROMPTS[kind]` keyed by decision id. `registry.ts` has an entry per `DecisionKind` (`kinds/<Kind>.tsx`); a new kind does not compile without one, and `kinds.test.tsx` fails on an `UnsupportedPrompt` stand-in. The rare kinds (Loop, R706ChooseDice, R509BlockPiles, P170aAssignSectors, ChooseName) and `GoBackRequestLine` load apart from the table chunk (`prompt/rarePrompts.ts`, `lazyPart.tsx`).
- `usePrompt()` gives `{ id, name, decision, asking, answer, selection }`; `answer(a)` sends once per decision. `PromptLayout` draws the shared shape (name, lead chip, one polite sentence, `meter`, `choices`, answers) and portals its parts into the home (`useDecisionHome`): the answers stand right to left in the dock (`prompt-answers`), primary at the right end, and as the fixed foot of the panel block; Tab reaches the primary first.
- Decision homes (`prompt/home.ts`, pure): `decisionHome(kind, side, plan)` gives `panel`, `dock` or `bar`; `askedByCard(kind)` is false for Priority, Mulligan, BottomCards, Discard and the two combat declarations. `detailPlace(kind, home, count)` gives `inline`, `list`, `window` or `sheet`. Exactly one of `decision-panel` (in `StackPanel`), `decision-dock` (in `ControlsDock`) and `decision-bar` is drawn, each with `data-decision-id`, `data-decision` and `data-home`. While the panel is the home the dock draws `answer-jump`. `/dev/table?prompt=<kind>&side=open|folded|log` shows each home.
- Decision detail (`prompt/detail/`): in a side column the Stack tab comes forward (`SideProvider`) and returns `DETAIL_HOLD_MS` (700) after the last answer. `StackPanel` draws `DecisionDetail`: a kicker, the asking card with the asked clause marked (`asked-clause`, from `AskingView.text` and `clause`, else `mayClause`), a run of triggers (`runMemory.ts`), the choices (`decision-choices`) and the rest of the stack (`StackRest`). Where the dock is the home a list stands in `DecisionWindow`; `DecisionSheet` is a phone's payment sheet. `asking.ts` holds the rules, `useAsker` joins `asking` with the view; a departed source keeps its last picture (`AskingView.identity`, `shownAsker`). `dev/askScene.ts` shows them.
- Asked quote (`detail/AskedQuote.tsx`): where the dock is the home the asked clause stands quoted under the question (`asked-quote`); a phone's bar quotes it on the question's line (`asked-quote-bar`) and a press opens the card's words.
- Asking marks (`detail/AskMarks.tsx`, `boardBadges.ts`): the asking card glows with "asking", its cause "just entered", and the card a chip or row points at is lit (`lightCard`), all as style rules by object id, so no card redraws.
- Forecast (`fx/forecast.ts`, `ForecastBadge`, `forecastWords.ts`): the top stack item's `ObjectView.forecast` is a badge on each object and pod it names and a line in the panel; a hovered legal target asks `Preview` and says the reply in its tip.
- Counted amounts (`countedLine`, `countedWords` in `eventText.ts`): a stack item's `ObjectView.amounts` is a "Now: X is 3" line; a `StepDone` with `amounts` is a log line.
- Stack hover (`stackHover.ts`): hover or focus on a panel item, a strip chip or the asking chip shows its preview, draws its arrows (`useStackArrows`) and lights its source and targets (`stackLights`).
- Coach anchors (`data-coach`; [tutorial.md](tutorial.md), Anchors): `ask`, `ask.question`, `ask.card` and `ask.primary` are on the home that is drawn; the answer buttons keep their ids (`pass.*`, `attack.*`, `pay.*`, …). Each id is drawn once.
- Card marks (`prompt/marks.ts`, `useCardMarks`): `markCards` gives `legal`, `dimmed` and `selected` (`HIGHLIGHT`); during a board choice (`isBoardChoice`) everything outside it dims to 0.4, its name row kept at AA contrast. A legal card wears `ring-2 ring-primary`, a chosen one `selected` with `ChosenMark`. Prompt cards carry `data-candidate`, never `data-object-id`.
- Keys: letters and digits are hotkeys outside fields and menus (`usePromptKeys`, `KeyHint`); focus starts on the answer the clock would give (`useDefaultFocus`).
- Cancel (`UndoButton.tsx`, `undo.ts`): every announcement step with `can_cancel` shows "Cancel the spell" or "Cancel the ability" (Escape); it sends `Undo`, which also untaps the mana tapped just before ([protocol.md](protocol.md), Decisions).
- Hand abilities (`prompt/activations.ts`): `abilityPlays` turns `PriorityOptions` (`abilities`, `unlockable`, `endable`, `suspendable`, `foretellable`, `turnable`, `faces`) into plays; `AbilityChooser` asks which, each with its cost and effect (`castDetail`). Room doors are marks (`useDoorFaces`).
- Zone marks: a graveyard or exile chip holding a legal card wears the legal ring and a play badge (`LegalBadge`, `useLegalCount`).
- Card prompts (`CardChoices.tsx`, the one picture grid for card choices): in the Stack column three to a row with quick buttons and search; without a column, or past `FILTER_FROM` (12) cards, in the choice overlay. A player target shows their commander's art (`PlayerFace`); a card under 76 px draws its compact face.
- Choice overlay (`prompt/choiceOverlay.ts`, `wantsOverlay`): portaled into `choice-host` over both boards (`CHOICE_AREAS`), dimmed (`bg-scrim`), a plaque of at most 80 % of the room (`overlayLayout`'s `PANEL_SHARE`); cards 120 to 160 px, shrinking to 104 (88 on a low window, 80 on a phone); several controllers' cards in one block per seat (`groupByController`). Its foot holds the sentence and View table (V). `/dev/table?prompt=targets-many`.
- Pick on board (`prompt/pickOnBoard.ts`, `PickOnBoardButton.tsx`): "Pick on board" (V) hides the overlay and lets the table choose; the home adds "Show choices" (V).
- Twins (`prompt/twins.ts`): cards of one name under one controller carry the same number in the window and on the table (`twinNumbers`, `twinStyle`); a label adds what tells them apart (`twinFacts`). `/dev/table?prompt=targets-twins`.
- Phone boards (`boardFloor.ts`): a phone's boards floor at `PHONE_FLOOR_PX` (64), below which they scroll and merge; the split keeps your pod line and a band of your cards first (`ownFirst`).
- Mulligan: the sentence reads `bottom_if_keep`, `bottom_if_mulligan` and `free_mulligans`; the client derives no count.
- Priority sentence (`priorityText.ts`): one short line as Arena words it ("Play a land or cast a spell, or pass.", "Responding to Bo's Giant Growth: …"); the narrow dock holds it whole on two lines from a window 840 px high, else leaves the spell answered to the strip (`prompt-lead`).
- Attack lines (`combat/plan.ts` `mine`): an attack by or at the viewer's side (teammates, the heroes in boss mode; `useCombatPlan`, `AttackLinesContext`) draws strong, others at 35 %.
- Nothing to do: the newest `NothingToDo` of the turn ("You have no creatures that can attack") shows in the steps it speaks for until the viewer answers, beside a prompt as a short status line.
- A play taken back: the viewer's newest `AnnouncementRewound` shows "<card> could not be played. <detail>" (`prompt/rewound.ts`) until the next answer; other seats read only that a play was not finished.
- PayMana (`payment.ts`, as `mana_cost.rs` reads it; `PayColumn.tsx`, `paySlots.ts`): a circle per mana owed (`paySlots`), filled with what paid it; sources grouped by what they make (`groupByMade`), one button per kind, Untap, and why a row is off. A source is offered only while the payment can still finish (`completable`, `candidates`); restricted mana follows `PayOptions.spend` (`spendRules.ts`); convoke, improvise, delve and life are rows (`PaymentSummary`). The home holds what is paid for ("Casting", or the ability's keyword, `PayOptions.ability`), the meter (`PayMeter`), Undo, "Pay for me" or "Pay the rest for me" (`PayOptions.proposal`, `fromPayment`, `completion`; the asked line `askedText`, `LAST_LIFE_ASKED`), Confirm while `covers` holds, and Cancel. `toPayment` sends `{ pool, restricted, taps, life }`. A mana ability that does more than add mana (`PayOptions.announced`) is offered as Activate and sends `{ Activate: ref }`.
- Mana shows what it is (`manaMade.ts`, `ManaStrip.tsx`, `sourceMarks.ts`, `paySwap.ts`): what a source gives comes from its `ManaOption`s or mana abilities, never words; the pool marks rider, restricted and kept mana; `ManaChoice` asks a mana ability's kind at priority.
- ChooseNumber (`numberChoice.ts`): starts on the smallest allowed number, skips `except`, draws the total with `cost` and `per_x`; an open range stops at 99.
- DeclareAttackers (`kinds/DeclareAttackers.tsx`): a click toggles a creature; with several defenders the last creature clicked goes to the next defender clicked (`combat/defender.ts`). A `required` creature reads "Must attack". In a shared team turn each player declares their own creatures with the teammates' choices shown (`prompt/partyAttack.ts`).
- DeclareBlockers (`kinds/DeclareBlockers.tsx`): a click blocks the one possible attacker, else picks the blocker and then the attacker. "Must block"; a menace attacker reads "Needs 2+ blockers" and Confirm waits (`blockersNeeded`).
- AssignDamage (`damageSplit.ts`): any whole split summing to `power`; the first split gives lethal (`DamageOptions.lethal`) in order; trample sends the rest to the attacked player (`damage-excess`); `unblocked` offers "Assign as though unblocked".
- ChooseTargets (`targetText.ts`): the engine's `wording`; one target answers on the press (`answersOnPress`); with a `total` a target that would pass it is not taken (`fitsTotal`). A trigger has no Cancel; its way out is the clock's `Remove` ([server.md](server.md), Response clocks).
- DivideAmount (`divideText.ts`): a row per target, each at least `MIN_SHARE`, summing to `total`, starting even.
- Quick selection (`QuickSelect.tsx`, `quickSelect.ts`): "Select all", "Select all owned", "Select all allied" (team modes) and "Unselect all"; one that breaks a rule is `aria-disabled` with the reason.
- ChooseCosts (`costsText.ts`): a toggle per optional cost; Confirm sends the indices ascending and is focused, so a blind press pays nothing extra.
- Loop (`loopText.ts`): presets 10, 100, 1,000 and a number; Stop (S); "Let it loop (draw)" for a loop that never ends; `folded` events move `seq` (`batchEnd`).
- R706ChooseDice (`diceText.ts`), R509BlockPiles (`pilesText.ts`) and P170aAssignSectors (`sectorsText.ts`): rows of toggles with the clock's answer focused; the last two are the game's questions in the dock.
- Generic prompt (`genericChoices.ts`, `GenericAnswers.tsx`): a kind without its own prompt says "This decision is not supported in the UI yet" and offers a button per answer (at most 12).
- OrderTriggers (`orderText.ts`): rows in resolution order, moved by ▲▼ or drag; under a coarse pointer pressed in order. The answer is the list reversed.
- YesNo, ChooseOption and ChooseMode (`choiceText.ts`): the engine's `text`; a YesNo of a run shows its place (`RunDots`) and "Always Yes"/"Always No"; ChooseMode with one choice answers at once, else Confirm waits for `min`.
- ChooseCards (`cardsText.ts`, `PromptCard.tsx`): from 13 cards, or 2 in a library search, `CardSearchField.tsx` narrows by name, type or text ("N of M"); `one_per_name` and `groups` close cards of a chosen name or group.
- Cost targets (`costTarget.ts`, `CostTargetWarning.tsx`): a card that both pays a cost and is targeted is badged, and the answer warns ("… It will have no target.") with "Pay anyway" or "Choose another"; it never refuses.
- ChooseName (`kinds/ChooseName.tsx`): searches the catalog; `looked` names are one click.
- OrderCards and Scry (`kinds/OrderCards.tsx`, `lookText.ts`, `kinds/Scry.tsx`, `scryPiles.ts`): numbered pictures moved by buttons, Alt and an arrow, or drag; an untouched scry keeps every card on top.
- ChooseReplacement (`replacementText.ts`, `oracleWords.ts`): a row per replacement with its source and effect.

## Combat overlay and previews

`features/table/combat/` draws what combat will do from the engine's `combat_forecast` ([engine.md](engine.md), [protocol.md](protocol.md)); the client never works an outcome out.

- `useBlockPreview()` (`forecast.ts`) is the table's forecast while no choice is pending and the engine's preview of the choice being made otherwise (`previewFor`).
- `CombatOverlay` is an `aria-hidden` SVG over the table column: lines under the strip with a faint copy above. `plan.ts` (pure) draws attacker to player, planeswalker or battle, blocker to attacker (coloured by outcome), unsent choices dashed.
- Attack badges (`AttackBadges`, `attackGroups`): the defender's pod or tile carries a badge per attacking seat with the count ("⚔ 3"); an attacked seat wears `data-attacked` and a red inner edge (`ATTACKED_EDGE`). More than `BUNDLE_OVER` (5) attackers at one defender fold into one heavy line with a pill ("4 attackers → Cy", `geometry.ts`). `?prompt=attack-sides&teams=2v2` shows attacks at two opponents.
- `rects.ts` measures anchors when they appear and once per frame while something may move; a clipped card is replaced by its pod or tile, a tile scrolled out of its strip by an edge mark (`phone-arrows.spec.ts`).
- Marks (`ForecastMarks`, `CreatureOutlook`): a sword and the damage dealt, "-N" taken and "Dies" (`data-doomed`), each a `role="img"` with words; a pod or tile a life chip (`LifeForecast`) and planeswalker chips (`WalkerForecast`); "≈" with `depends_on_choice`. The key (`CombatLegend`) lists only lines on screen.
- Total (`ForecastTotal`, `forecastTotal.ts`): under the combat declarations the dock or bar sums the forecast for the viewer's side ("Deal N", "Take N", "Lose N", "Kill N", "· lethal", "No damage"), always drawn so the dock does not move (`combat-forecast.spec.ts`).
- The declarations publish their pending choice (`usePublishPending`, `pending.ts`; in a shared declaration the teammates' too, `PendingCombat.team`) and end with `PreviewOutcome.tsx` for a screen reader.
- Preview ([protocol.md](protocol.md), Preview): `session.preview(decision, answer)` keeps only the newest reply (`store.preview`); `usePreviewRequest` asks `DEBOUNCE_MS` (80) after the last change.

## Table feedback

`features/table/fx/` draws short animations for what a batch did. They decorate the true state, which the table already shows when they start: nothing waits for them, no answer is delayed, and ending one only removes an attribute.

- `watchBatches(store, fx)` (`batch.ts`) subscribes to the play store. `batchBetween(prev, next)` takes a change for a batch only when `seq` moved on by exactly the events appended to the log, so snapshots, decisions and chat never animate. `deriveEffects` (`derive.ts`, pure) returns `Effect[]` in a fixed order.

| Effect | Comes from | ms |
|---|---|---|
| `attacked`, `blocked` | `AttackersDeclared`, `BlockersDeclared` and the combat diff | 500 |
| `damaged` | a permanent: `DamageDealt`, else newly marked damage; a seat: the life diff | 550 |
| `healed` | a seat: the life diff | 550 |
| `entered` | a permanent that was not on the battlefield | 350 |
| `died` | battlefield to graveyard, or named by `CreatureDied` (a token); at most 24 a batch | 500 |

- A `died` effect carries the card's last look, so a ghost stands where it was (`GhostCard`, `aria-hidden`); a player who loses takes their permanents out without ghosts. A lane whose last permanent died keeps its place while the ghost plays (`useGhosts`).
- `createFx` (`store.ts`) keys effects by card, seat and row; one timer per kind and batch removes them after `FX_MS`; a batch plays at most 120. `mode` (`off`, `reduced`, `full`) is read every batch; `reduced` plays still highlights only.
- `TableOptions.effects` is on except under vitest; a test turns it on with `renderTable({ options: { effects: true } })` and fake timers.
- `Card` sets `data-fx` and `data-fx-side`, `LifeFx` wraps the life figure. Durations are `--fx-<kind>-ms` in `fx/fx.css` (`fxCss.test.ts` holds them equal to `FX_MS`); `--fx-slow` stretches them.
- `fx.travel` (`travel.ts`, `places.ts`, `FxTravel.tsx`) flies the moves of `deriveMoves` with the Web Animations API on a fixed `aria-hidden` layer: sources are measured before React draws the batch, destinations on the next frame (`measurePlace`); `planFlights` staggers the legs and `keyframesOf` poses each one: a dip as it leaves, an arc (`arcBow`) to the readable top, a landing that overshoots and settles, each pose easing into the next. Nothing flies under `reduced` or `off`, and a new batch with moves ends the previous flights.
- `fx.strikes` (`strikes.ts`, `strikeLayer.ts`, `FxStrikes.tsx`, `full` only): combat damage dealt before anyone has priority is a strike, one per source and damage step; the source's picture winds up, lunges at what it damages and comes back in `STRIKE_MS` (1.1 s), holding the targets' `damaged` effects and ghosts until the hit (`splitImpacts`, `holdDeaths`).
- Moves to the stack and on, the spotlight, target arrows and the hand's reasons are designed in [ui-design.md](ui-design.md), Playing is legible. `stackTargets.ts` lists each stack item's targets with `gone` read from the view and log; `combat/stackArrows.ts` plans them as `target` lines in `CombatOverlay`'s `stack` layer, above the strip from 640 px; on a phone it runs under the sheet with a faint `stack-ghost` copy above, as the combat lines do.
- A crowded stack (`stackGroups.ts`, pure): neighbouring items that are the same ability of one source and controller, or copies of one spell, fold into one chip with "×N". `chipsThatFit` keeps the top chip and what fits; the rest go behind one "+N more" button that opens the Stack tab. A stack anchor is `data-stack-chip`, else `data-stack-members`.
- Staging: the top chip carries `fx-stage-top` (raised, rising in over `--fx-arrive-ms`), the chips under it stand at 0.8 until hovered; a drawn card rises 8 px on the same beat (`drawn`). The effects move pose to pose as [ui-design.md](ui-design.md) (Feel) sets out.
- Log wording that needs the surrounding events (`eventContext.ts`): the resolving spell ("X counters Y"), an activation's targets, and an ability's source, so a resolving ability reads "An ability of X begins to resolve".
- An ability the Ring gives (`granter.ts`) is named after the Ring in the log, stack, preview and trigger order ("The Ring's ability triggers (Nazgûl, Ana's Ring-bearer): …"), from the event's origin or `EventNames.granter`.
- Table moments (`moment/`): `watchMoments` shows public events to every seat: `Revealed` cards as compact tiles with who and why (`RevealTile`, at most 150 px wide, in a list of at most 34 % of the window; the preview shows the card as revealed, `PreviewTarget.shown`), a die (`rollFaces`) and a coin turning in 3D (`CoinFace.tsx`). At most three stand for `momentMs`; Escape or Dismiss ends them. A coin call is a `ChooseOption` drawn as Heads and Tails.

## Turn cues

`features/table/turn/` shows whose turn it is and what the game passed, from the batch that arrived. A cue only reads the play store: none waits for, delays or paces an answer, and each reads what every seat sees ([ui-design.md](ui-design.md), Turn and focus).

- `feed.ts`: `deriveFeed` (pure) gives `{ banner, lines, skipped, announcement }` for one batch (`feedBetween` for two play states). A step is skipped when it began and ended inside the batch with a round of priority passed. The lines are the skip note, "You had no plays" for the viewer's own main phase passed without a yield, and the newest line the log does not draw quietly. `feedLeak.test.tsx` requires equal feeds for games that differ in one hidden card or in pace.
- `timing.ts` holds the times of [ui-design.md](ui-design.md) (Turn and focus); `bannerTimes(reduced, slow)` stretches them by the dev route's `?slow=`.
- `useTurnFeed(onFeed)` calls back for every batch while the table draws its timed cues (`TableOptions.cues`, on except under vitest).
- `TurnBanner.tsx` is a band in the top bar's free room after the step ladder (`TopBar` draws it as its spacer, so nothing moves or is covered); `bannerPlace` hangs it under the bar where the room is under 112 px. It names the round; a polite live region (`turn-announcement`) says the same with the turn number. `TurnTicker.tsx` is one line in the strip's bottom row. Both are `aria-hidden`.
- Control of a player (CR 722): the turn badge adds "you control them", "Bo controls you" or "Bo controls them" while `TurnView.controlled_by` is set (`turnText.ts`), and the hand dock shows the controlled seat's hand to its controller (`handSeat`), who plays from it.
- `StepLadder.tsx`, `ladder.ts`: the step marks in runs of one phase (`phaseRuns`, `pipStates`: lit, passed, to come, skipped). They are the stop buttons; for a seat that cannot set stops the ladder is `aria-hidden` and the badge says the same in words.
- `phase.ts`, `usePhase.ts`, `PhaseTag.tsx`, `phase.css`: `phaseOf(step)` gives `{ id, name, icon }`; `TableGrid` writes `data-phase` on the table root and `phase.css` points the live tokens at that set; what takes the theme carries `data-themed`. `phaseTokens.test.ts` holds the contrast and colour-vision distances of [ui-design.md](ui-design.md) (Phase themes) with `test-utils/vision.ts`.
- `turn.css`: the banner's fades and the ticker's rise. `cueTokens.test.ts` holds the contrast of the cue tokens, seat edges and priority dot in both themes.
- Tests drive a table with `renderCueTable` (`test-utils/cueTable.tsx`) and batches from `test-utils/turnEvents.ts`.

## Sounds

`features/sound/` plays short, quiet sounds at the table, synthesized with WebAudio, so no sound file ships.

- Cues (`cues.ts`, pure): `soundCueBetween(prev, next)` gives at most one cue per change of the play store, the strongest first: `won` when the result names the viewer, `turn` when the viewer's own turn begins, `decision` when a decision for the viewer arrives while none was pending. A first view, a spectator's table and any other seat's turn, decision or win give none. `playCue` (`synth.ts`) plays one to three sine notes of 160 ms.
- The table (`tableSounds.ts`, pure): `tableSoundsBetween` reads the batch of `batchBetween` (a snapshot, a decision or chat is none) and gives the sounds of its events, each kind once, the strongest first, at most three: attack, block, hit, die, cast, counter (also a fizzle), resolve, gain, land, shuffle, draw. A draw or a shuffle of another seat is its hidden event, so every seat hears the same and no sound tells a hidden card. `playTableSound` (`tableSynth.ts`) plays the voices of `TABLE_VOICES` (tones gliding and band-passed noise, each under 400 ms) `SOUND_GAP_SECONDS` apart on the audio clock: no timer waits and no answer is delayed.
- Settings (`soundPrefs.ts`, every access in try/catch, followed by every tab): `mtg.sounds` (`off` mutes everything), `mtg.sounds.table` (`off` keeps the cues only) and `mtg.sounds.volume` (0 to 1, default 0.7, where the cues sound at their old peak of 0.05). The switches are "Play sounds" and "Play the table's sounds" in the Full Control menu; the settings page has both and a volume slider that plays a cue as it moves.
- `useSoundCues` runs in `GameTable` while `TableOptions.sounds` is on (everywhere but under vitest and the replay viewer); a browser without WebAudio, or before the page was clicked, plays nothing and throws nothing.
- Motion that goes with them: a tap lays a card down and an untap stands it up in 150 ms (`TAP_MOTION`, `motion-safe` only); the damage shake, travel, strikes and spotlight are the table effects above.

## Pace controls

The Priority prompt's controls (`prompt/PassControls.tsx`, in the controls dock), over the wire rules of [protocol.md](protocol.md) (Pace of play) and the privacy rules of [ui-design.md](ui-design.md) (Priority, stops and information leaks).

### Primary button and yields

`data-slot="primary-action"` answers `Pass`. `primaryLabel` (`passWords.ts`) is display only; "Pass priority" is its `aria-description`. Resolve and End turn are never one button: in the last window of the viewer's turn over an empty stack (`lastWindow`) no primary button is drawn, so a Resolve pressed twice never ends the turn.

| Situation | Label |
|---|---|
| a spell on the stack | "Resolve <top spell>" ("Resolve" in a short dock) |
| the viewer's turn, before the last window | "Next: <next step>" |
| the viewer's turn, End step, empty stack | no primary button; "End turn" alone |
| another seat's turn | "Continue" |

`dockForm(regions)` (`layout.ts`) sets the words: `full` (from `DOCK_FULL_MIN_MAIN_PX`) with key hints, `short` with short words, `compact` on a phone.

- "End turn" (`secondary-action`, `endTurnShown`) asks `yieldUntil('EndOfTurn')`. "More ways to pass" holds "Resolve all" and "Pass until my next turn".
- "Resolve all" (`resolve-all`, from `RESOLVE_ALL_FROM` (2) objects on the stack, out of Full Control) stands beside the primary button and asks `yieldUntil('Resolve')`; End turn then waits in the menu.
- A yield is asked once per prompt; under Full Control the server refuses yields, so neither End turn nor the menu is drawn.
- `YieldIndicator` ("Passing until the end of turn", "Stop passing") shows while `yielding` is set (only `Welcome` and `Yielding` set it).
- Take-backs (`TakeBackControls.tsx`, `takeBackText.ts`; [protocol.md](protocol.md), Take-backs): the seat's offer is "Take back casting Shock"; a seat in `waiting` gets the request with seconds left, Allow and Decline (`voteTakeBack`); endings and refusals are a status line for `TAKE_BACK_NOTICE_MS` (6 s).
- Going back (`GoBackControl.tsx`, `goBackText.ts`; [protocol.md](protocol.md), Going back): the seat's offer is "Back to Precombat main" in the dock's head (`go-back-slot`, Backspace); a request asks the seats in `waiting` to Allow or Decline (`voteGoBack`), the asker can Cancel (`cancelGoBack`). A request holds the room it needs in the head (`data-request`). The log reads "Ana went back to the precombat main phase". `/dev/table?goback=ask|wait`.
- Undoing mana (`prompt/manaUndo.ts`): at priority a source in `PriorityOptions.undo_mana` is legal and a press untaps it (`UndoMana`); one with a refusal says why ("That mana was spent").
- Stack stops (`stops/StackStopsMenu.tsx`, `play/stackStops.ts`): "Ask me on the stack at" every object, opponents' only, or only what targets me or mine (`AutoChoices.stack_stops`), saved with the account.
- Auto-skips (`table/autoSkips.ts`): "Auto-skip triggers" (`stops/AutoSkipToggle.tsx`, saved with the account) with its list of auto-passed abilities; "Pass until my turn" (`stops/PassTurnToggle.tsx`) sends `Yield { MyTurnThrough }` or `CancelYield` and lasts one game. A stack chip, the stack preview and a trigger's question offer "Auto-pass this trigger", "Always Yes", "Always No" or "Always use this order", each sending `AutoSkip` before the answer.

### Stops and Full Control

`features/table/stops/` and `play/session.ts`. The server decides the windows ([protocol.md](protocol.md), Stops and Full Control); the page asks and shows what the server holds.

- `stops` (`{side, step, keep}`) and `fullControl` (`Off`, `NextWindow`, `Held`) are replaced whole by `Welcome`, `Stops` and `FullControl`.
- Default stops (`play/flowPrefs.ts`, `DEFAULT_STOPS`): the own declare attackers and postcombat main, at a fresh table's first `Welcome` for a seat that saved none.
- By-hand window (`play/byHand.ts`): the server holds a seat after its own `manual_owed` spell or ability resolves, an ability is left to the table (`AbilityLeftToTable`) or a by-hand line comes due (`ByHandDue`); the Priority prompt reads "Apply <Card>'s text by hand, then continue."
- The step ladder is the stop ladder (`turn/StepLadder`, `StopMark`, `play/stops.ts`): each step that gives priority is a button (`data-slot="stop"`, `aria-pressed`, `data-keep`); untap and cleanup take none; one tab stop. A press sets a one-turn stop or clears one; Shift or Keep sets a lasting stop (`pressRequest`).
- `StopControlsProvider` holds the Keep toggle, the side ("Mine" or "Theirs", `StopSideSwitch`) and `press`. The ladder sits in the top bar from 1024 px (`TablePlan.ladderInBar`), else in the Stops panel.
- `StopsDock` is the dock's Stops button: its panel (`StopsBar`) holds the ladder where the bar has none, Full Control (`FullControlToggle`) and the auto-pass switches; the button names what is held (`paceMarks`: "Stops, 2 set, passing until my turn").
- The Full Control menu (`FlowMenu.tsx`) ends with the pace settings: "End my turn by hand", the auto choices ("Order my triggers by timestamp", "Assign combat damage for me", "Stop where my permanents can act", "Always pay for me", "Even with life, sacrifices and other costs"; `session.setAutoChoices`, saved with the account), the sounds and the default stops. "Always pay for me" is answered on the server, so it never shows a prompt.

### Response clock

- A `Decision` with `deadline_ms` sets `pending.deadlineMs`; the session counts it down (`PlayState.clock`) and at zero clears `pending`.
- `prompt/ResponseClock` shows "Passing for you in 7 s" (`clockText.ts`) as a `role="timer"`; the last three seconds are urgent (`data-urgent`).
- Away seats (`play/awayClocks.ts`, `AwayMark`, `presenceText.ts`): `Presence` starts that seat's clock; the waiting line adds "Bo is away: the game acts for them in 12 s".
- Timer bank (`BankMark`, `bankText.ts`): the public `PlayerView.bank` as an hourglass and count; a spend reads "N used" for five seconds (`data-spent`).
- Turn time (`TurnTimeMark`, `lib/turnTime.ts`): each seat's time on its own turns as m:ss, ticking on one shared second (`useSecondTick`).

### Keys

| Key | Action |
|---|---|
| Space | presses the primary button |
| Enter | presses "End turn"; where none is drawn the primary button (`enterYields`) |
| Shift+Enter or another modifier | nothing |
| Ctrl alone | Full Control `NextWindow`; again, Off |
| Ctrl and Shift | Full Control `Held`; again, Off |
| Backspace | "Back to <step>" while offered |

Space and Enter act only when nothing has the keyboard (`isFocusFree`); `useFullControlKeys` follows the same rule and `ModifierChords` fires on release, so Ctrl+Shift+I and Ctrl-click do not count. A card's question in its home follows [ui-design.md](ui-design.md) (Keys) through `prompt/homeKeys.ts` (`useHomeKeys`).

## Replays

- `/replay/$gameId` (`features/replay/ReplayPage`) loads `GET /api/games/{id}/replay` (`net/replays.ts`, `readReplay`) and draws the real `GameTable` over a store it writes and a session that refuses every action (`replaySession`). `createReplayPages` (`replayPages.ts`) loads each seat's later pages in order behind it; the slider spans the whole replay, a step not loaded yet shows "Loading steps…", a failed page "Some steps did not load." with Try again. `TableOptions.replay` makes the strip and badge say whose turn and step it is (`replayLine`) and drops the waiting marks; no sound and no tour run.
- `createCursor(steps)` (`replayModel.ts`, pure) gives the view and the log after any step, folding with `applyBatch` and `appendLog` from a frame kept every `CHECKPOINT_EVERY` (20) steps, so a step forward costs one fold and a jump back at most twenty.
- A toolbar in the place of the pass controls (`SpectatorControlsContext`) holds First, Back, Play or Pause (a step every `PLAY_STEP_MS`, 900 ms), Forward, Last, a slider, "N / M" and "Seen from": `withPerspective` turns the table to that seat as a spectator's view, loading that seat's own replay once (its hand face up) and keeping the step.
- A finished game in My games has a Replay link and the game-over screen "Watch the replay"; a game without a replay (not ended, not recorded, a tutorial) says so with a link to My games.

## Accounts and games pages

Sign-in uses the server's accounts ([server.md](server.md); bodies in [protocol.md](protocol.md)). A guest needs no account. A server without `DATABASE_URL` answers 503 `accounts_unavailable`, and the app then offers no sign-in.

- `net/accounts.ts` `createAccountsApi` sends `credentials: 'include'`; a failure is an `AccountError {code, status, retryAfter}`, and `AUTH_ERROR_CODES` is a `Record` over the generated union, so a new code needs words to build.
- `features/auth/store.ts` `createAuthStore` (`appAuth`, started by `AuthProvider`): `status` is `loading`, then `signed-in`, `signed-out` or `unavailable` (503); an answer older than the newest question is dropped.
- `/login` and `/register` (`AuthScreen`, `AuthForm`) check username and password with copies of the Rust rules (`rules.ts`); the password lives in no React state. Field problems sit in a polite region in `aria-describedby`; every `AuthErrorCode` has a sentence and a field (`errors.ts`; a wrong sign-in names neither half). With registering closed (`GET /api/auth/options`, or 403 `registration_closed`) the page says "New accounts are made by an admin".
- `next`: `sanitizeNext` (`features/auth/next.ts`) accepts only a path on this site (no `//`, backslash, control character, fragment or `/login`), since a seat token must not travel in a query; `parseAuthSearch` always names the key.
- `/precons` (`PreconsPage`, `net/precons.ts`; 503 `cards_unavailable`): `PreconFilters` (search, set, deck check, sort) over `PreconRows`. A badge follows `statusOf`; an illegal precon adds a pill (`LegalityPill`) and Play stays enabled. `PreconDialog` shows each card and, when not Verified, its clauses as each reason's `quote` (`ClauseList`); "Copy list". Play (`usePlayPrecon`) creates a game with `deck: "precon:<code>"` for seat 1.
- `/games` (`MyGamesPage`, `GameRows`): "Continue" opens `/game/<id>`; a game that failed to resume has "Failed", the reason and "Remove"; a finished game has a Replay link.
- `/accounts` (`AccountsPage`, admins): makes accounts, sets a new password and removes an account. "Make a password" fills `generatePassword()` (16 characters without look-alikes); `CredentialsPanel` shows the credentials once with "Copy both". A 403 `forbidden` drops `is_admin`.
- `/admin/games` (`GamesPage`, "Live games"): `LiveGames` lists `GET /api/admin/games`; "End game" asks first (`EndGameDialog`, a reason of at most 200 characters).
- `/settings` (`SettingsPage`): `ChangePasswordForm` keeps this session; `DeleteAccountSection` asks for the password and refuses for the admin (409 `admin_account`).
- `/support` (`CardSupportPage`, `net/cardSupport.ts`; [server.md](server.md), Card support): the share of Commander-legal cards that play automatically with the seven states, a trend line ("Show as table"), popularity buckets, the feed (`feedLine`) and "What we are missing" (search, state filter, 50 rows a page). `useCardSupport` refreshes every minute while visible.
- `/decks` (`DecksPage`, `net/decks.ts`): a `DeckRow` shows name, format, count, commanders and the marker (`DeckMarker`: Verified, Whole deck runs, Played by hand or Unchecked; `checkNote`) and an illegal deck's pill. Export has three formats; Delete asks first. Groups (`features/decks/groups`, `net/deckGroups.ts`): collapsible sections (`GroupedDecks`, folded state on the server) in the owner's order, Ungrouped last; a deck may be in several. A row's `DeckGroupsMenu` toggles groups and makes one; a drag moves a deck to a group (Ctrl or Alt adds it). An account without groups is offered Fun, Hardcore and Dungeon. Import shows the check first (`ImportCheck`, `POST /api/decks/check`).
- `/decks/$deckId` (`BuilderPage`, route `decks_.$deckId.tsx`): the search (`useCardSearch`) waits 250 ms and pages 40 hits; the deck is a draft of pure functions (`deckEdit.ts`, at most 250 cards); Save sends it whole; leaving unsaved asks (`useUnsavedGuard`).
  - Deck check (`report.ts`, pure, over `DeckReport`; [deck-check.md](deck-check.md)): a counts line, a `SupportMark` with plain reasons on every line that is not Verified, and legality apart. `CheckBar` adds "N cards to read"; `ToRead` (`lib/toRead.ts`) draws that count as a link wherever a deck is shown.
  - Live check (`useLiveCheck`): a draft that differs from the saved deck (`checkKey`) is posted to `POST /api/decks/check` after 600 ms at rest; until then the saved report shows "as saved".
  - The deck pane (`DeckPane`): pictures by type (`PictureZone`, `CardTile`) or a list (`LookToggle`), each line with "Play by hand" (`ByHandToggle`); tabs Cards, Stats (`StatsPanel`) and Played by hand (`HandList`). `SaveBar` says "All changes saved.", "Unsaved changes.", "Saving…" or why it cannot save; legality never stops a save.
  - Commander slot (`CommanderSlot`): a card enters the command zone only after the server's check accepts it (`judgeCommander`, `commanderCheck.ts`). The commanders' identity (`identity.ts`) feeds a colours filter.
  - Card preview: each clause the game cannot resolve (`CardDetail.reasons`, spans in Unicode scalar values) is underlined with a note number (`clauses.ts` `segmentsOf`).
- Art (`ArtPicker.tsx`, `artChoice.ts`, `net/printings.ts`; [server.md](server.md), Art): "Choose art" opens the card's printings newest first with a filter; a choice is saved at once (`PUT /api/decks/{id}/printing`, `setPrinting`); "Use this art in all my decks" stores the preferred art (`/api/me/printings`). The lobby draws `DeckPicture.printing_id`, the table `ObjectView.identity.printing_id`.
- Fix marks (`features/fixmarks`; [server.md](server.md), Fix marks): `FixMarkButton` ("Mark important to fix") on the builder, previews and the card menu for cards that are not Verified, with a note of at most 280 characters; a refusal reverts with the reason (`describeMarkError`).
- Not-validated list (`features/decks/unvalidated`): `/decks/unvalidated` and `/decks/$deckId/unvalidated`; `useUnvalidated` checks each deck, `model.ts` merges or groups the cards (`mergeDecks`, `groupByDeck`); each card shows its clauses (`DiffersList`, `ClauseList`) and "Play by hand in <deck>" (`PlayByHand`).
- Tournaments (`features/tournaments`, `net/tournaments.ts`; [server.md](server.md), Tournaments): for signed-in players (`SignedInOnly`). `/tournaments` lists and creates; `/tournaments/join/$code` signs up alone or into a 2v2 team; `/tournaments/$tournamentId` (`TournamentPage`) shows the round, the organiser's one next step (Start, Pair next round, Finish), standings (points, W-L-D, OMW%, GW%, OGW%), rounds with result pickers and "Play your game", and entrants; it reloads every 15 s while running.

## Delves

The run pages and the boss table of [delves.md](delves.md).

- `/delves` (`DelvesPage.tsx`): the player's runs under way and a folded "Past runs", the new-run form (Heat, optional seed code), joining by invite code, and the rules in short (`DelvesRules.tsx`). `/delves/$delveId` (`DelvePage.tsx`) follows one run over its socket (`followDelve` in `net/delves.ts`): frames show at once, a lost socket reads the run once over REST and reconnects with the game socket's backoff. Each stage says its next step (`nextStep`); the end shows a summary.
- Theme: tokens `delve` (ember), `on-delve`, `delve-stone`, `relic` (gold); the root's `data-delve-theme` (`floorTheme`) swaps them for the Drowned Spire, Ember Foundry and Gloamwood sets. `RunHeader.tsx` shows stage, Heat, hearts, seed code, each hero's life bar, gold, colours and relic chips (folded on a phone); `DescentNotice.tsx` marks a new theme.
- Lobby (`PartyLobby.tsx`): a card per hero with commander art, deck and Ready or Choosing, the host's bot allies and Descend once all are ready.
- Deck picker (`DeckPicker.tsx`, `deckPicker.ts`): Commander decks and precons as cards in collapsible sections shared with the lobby's chooser (`folds.ts`, `GroupToggle`), with search, a colour filter and a large preview; nothing is sent before Take.
- The descent (`BossLadder.tsx`): a vertical path of boss portraits (`BossPortrait`, the art of `Boss.art`) and camps, each cleared, current, next or locked, with who voted for the next camp.
- The vote (`VotePanel.tsx`, `ballots`, `voteWaiting`): the two camps as large buttons with their voters, changeable until all voted, and what the vote waits for. The party vote (`BallotPanel.tsx`, `partyVote.ts`) takes a risky relic or a party event's choice with Abstain and a clock (`DelveView.ballot_seconds`).
- Scenes (`DelveOffer.tsx`): card picks and shop cards as pictures (`NamedCard.tsx`); relics as `CustomCardFrame` cards edged by rarity (`RarityTag.tsx`, `rarity.ts`); the trader with the purse; the campfire's Rest, Reforge and Temper; an event as a story card whose choices split into Cost and Reward chips (`EventScene.tsx`, `eventEffects.ts`), a choice the hero cannot take shut with its reason (`blockedReason`, `heroFacts`).
- Satchel and upgrades (`upgrades.ts`): the header lists each hero's Satchel and upgrades (`HeroGear`, banes in red); the Mirror Pool (`MirrorPool`) duplicates a card (`DelveView.mirror`); a card or relic loss cannot be skipped.
- Results (`ResultPanel.tsx`, `Run.results`): "What happened", a row per answer with what was gained and paid, also in the chronicle.
- Leaderboard (`DelvesLeaderboard.tsx`; `depthWords`, `orderBoards`): a tab per Heat; each entry has rank, player, depth, commanders, party size and day. From the `aside` breakpoint it stands in the right gutter in a 16rem column, below that after the content (`delves-leaderboard.spec.ts`).
- A fight (`BossIntro.tsx`): Enter the fight, the lost-heart note, the host's Retreat (confirmed, naming the heart it costs); in the game page `FightLobby.tsx` (`GameInfo.delve`) replaces the lobby, and the page returns to the run when the fight ends.
- Motion is `motion-safe`; `/dev/delve?state=lobby|map|fight|relics|cards|shop|campfire|event|bargain|discard|surrender|result|victory|defeat|ballot|list|descent` shows each state on a fixture.
- At the table: a Spirit and a boss phase are seat chips (`campaignFacts`), phase emblems and relics emblem chips. A boss seat carries a crown and the `boss` edge, a fallen hero the Spirit look (`table/campaign/`, `campaign.css`).
- Boss mode (`BossLayout.tsx`, `layout.ts` `BossSides`, `bossSidesOf`): the boss's side on top (its board wide with its pod, minions in columns), the party at the bottom (the other heroes as tiles over their boards, your board below). The three rows share the height (`bossSplit.ts` `splitBoss`, `bossRows.ts`, `Regions.party`): your card is the largest rung at which the rows fit with the boss's card at its fair share of yours (`BOSS_FAIR_SHARE`, 0.66) and the allies' at `ALLY_SHARE` (0.6), the boss then growing to `BOSS_SCALE` (0.85) of yours within `BOSS_SIDE_MOST`; a held split that starves the boss gives way (`holdBoss`). The boss's side splits by permanents (`sideShares`, `sideFit`, `leadCard`, `minionCard`); a minion over narrow lanes keeps a two-line pod (`minionOneRow`). The allies share their band by permanents (`allyShares`), a tile strip under `ALLY_ROW_MIN_PX`. The boss's board keeps room for a few permanents from the start (`BOSS_READY_COUNTS`); an empty board elsewhere is one line (`ALLY_LINE_PX`, `OWN_LINE_PX`); an idle hand dock is a slim bar (`HAND_SLIM_PX`, `handSlim`). Boss mode and Opening hands: the opening decision floats in the centre as at every table. A phone shows tile strips over one board; under `SHORT_PHONE_PX` (760) the bars keep to one line (`TILE_LINE_PX`, `SeatPanel` `fold`, `bossGapPx`). The menu offers Boss, Grid and Focus.
- Boss abilities (`campaign/bossAbilities.ts`, `BossAbilities.tsx`): one row of chips over the boss's side from `BossView`, the rest counted on "All". The phases are a pill after the turn badge (`PhaseCountdown.tsx` `BossPhasePill`) whose words fit its width.
- Custom cards (`campaign/customCards.ts`, `CustomPreview.tsx`): an ability chip, the phase pill or an emblem of the campaign content opens the card preview as a framed card (`PreviewTarget.custom`, `customPreviewId`).
- Spirits: a batch that makes the viewer a Spirit shows "You are a Restless Spirit" (`SpiritMoment.tsx`); a Spirit holding priority gets `SpiritPanel.tsx` with ectoplasm and haunt actions (`haunt.ts`, `SPIRIT_ASKED`); the run page lists the ways back (`RevivalNote`).
- A boss phase that begins hangs a banner from the top bar ("Phase II · The Nest Stirs", `PhaseBanner.tsx`), never for a snapshot.
- A cost a rule drew anew (`ObjectView.cost_now`): a pip strip over the printed cost (`CostNowMark.tsx`), "Costs now" in the preview, and the hand's Mana reason reads it; a hero's pod carries the round's colours (`PlayerEffect::CostColorsDrawn`).

## Reviewing cards

`/review` is the one place where a player reviews the cards that need attention ([cards-dsl.md](cards-dsl.md), Read tier; endpoints in [server.md](server.md), Reads): `?deck=<id>`, `?precon=<code>`, `?mine=true` (the account's decks) or none (every card waiting for a first read). `/read` with the same parameters forwards to it, and every link to reading or checking cards opens it (`readPath`).

- `net/reads.ts` `createReadsApi` is the typed client of `GET /api/reads`, `GET` and `PUT /api/reads/{oracle_id}`; a failure is a `DeckError` (`stale_read` among the codes).
- Items (`features/reads/review.ts`, pure): To read is the `ReadQueue` (drafts that run Unverified or take more reads). To check is the target's cards played partly or wholly by hand (`useCheckCards`), less those to read; with no target there is no To check.
- `ReadPage` (route `review.tsx`) sends a visitor signed out to sign-in and tells a server without accounts. `ReadView` has a header (`queueWords`), progress ("5 of 12 reviewed", `progressOf`) and the ways out; from `lg` a list beside the card (`ReviewList`), below it a "Card 2 of 12" bar with Previous and Next. A verdict or Checked opens the next open card, preloaded, announced politely; the last shows "Every card is reviewed".
- A card to read (`ReadCardView`, `useReadCard`): picture, name, state, counts, the account's verdict and `ReadSheet` (each Oracle clause beside the game's words, `engineWords`; a row's tone is an icon and words with a `support-*` edge), then "Reads right" or "Reads wrong" with a note of at most 280 characters. A card to check (`CheckCardView`): picture, line-marked Oracle text (`LineMarksList`), reasons, "Play by hand in <deck>" and "Checked".
- Wording-only bulk (`BulkApprove`): the cards `GET /api/reads/bulk` lists (every differing clause matches by wording alone) are offered as "Approve N wording-only"; its dialog shows each pair with the changed words marked, and `PUT /api/reads/bulk` approves them. `/read/bulk` (`features/bulk-reads`) lists every such card grouped by rule.
- Keys (`reviewKey`, `ReviewKeys`): C reads right or checked, W reads wrong, J or Right next, K or Left previous, H plays by hand in the card's only deck, ? shows the keys. The verdict buttons stay `aria-disabled` for `READ_DELAY_MS` (2 s) after a draft appears, so nobody judges a card unread.
- The server keeps the verdicts; the browser keeps the current card and the cards checked per queue (`localStorage`). A 409 `stale_read` shows "The rules changed" with "Load the new version". After Reads wrong the screen offers "Play by hand in <deck>" when a deck is reviewed, else a link to `/decks/unvalidated`.
- `ReadDialog` is the card to read in a dialog, without its picture. The table's pinned preview offers "Read its rules" to a signed-in player for a card on a read or with clauses by hand (`readableOf`); the dialog lives in `CardPreview` and reads its client from `ReadsApiContext`.

## Learn

`/learn` (`features/learn/LearnPage`) shows the course of [tutorial.md](tutorial.md) as a numbered path whose next lesson is the one primary button, then "The app": the manual-panel lesson and the page tours (`tutorials.ts`). Done marks are kept per browser (`localStorage` `learn-done`); the Play page's `LearnCard` counts the lessons done.

- A lesson: `startLesson` posts `POST /api/tutorial {lesson}` ([server.md](server.md), Tutorial table), keeps `sessionStorage` `tutorial:<game>` and the tab's practice seat (`practice:seat`, sent as `replaces` by the next start, so a tab has one practice game), and opens the seat link. Leave lesson and Back to lessons close the socket and post `POST /api/tutorial/end` (kept alive); Restart and Next lesson close the socket and start the next game in its place. `GamePage` wraps that game's session in `lessonSession` (no saved preferences, `SessionDeps.savedPrefs: false`) and mounts `LessonHost` with the `Coach`; a lesson's finished game stays on its table under the coach's last card. Steps, anchors, gate and coach: [tutorial.md](tutorial.md).
- The manual panel: `lessons/manual.ts` on the `mana` lesson's table; its do steps allow `manual` (the gate lets `Session.manual` through) and are done when the Commands panel shows or the seat's own `ManualAction` is in the log.
- The table holds the card preview closed while the coach lights anything but a card to look at (`holdPreview` in `preview.ts`), shows a held hand card with the reason `Lesson` ("Later") and dims the primary button while the step holds passing (`usePassHeld`).
- Page tours (`pageTours.ts`, `PageTourHost` in the root layout): one tour per page, in parts by path, on the Learn coach and its anchors ([tutorial.md](tutorial.md), Page tours). `startPageTour(id)` opens the part of the current page; a part that ends before the next page says where to go, and the next part starts when that page opens. Building a deck (`/decks`, then a deck's builder), Choosing a deck and seats (`/new`, then the lobby), Reviewing cards (`/review`), The rules lexicon (the lexicon dialog on `/learn`, held open and modeless while the tour runs, `lexiconStore.held`).

## Dev routes

Every `/dev/*` route exists only with `import.meta.env.DEV`; `devBuild.test.ts` fails if a fixture marker or card name reaches the production bundle, and each route has a test that it answers "not found" when DEV is off. By hand: `pnpm build && ! grep -r dev-table-fixture dist`. The parameters are read in the route and fixture files; this is what each stands for.

| Route | Stands for |
|---|---|
| `/dev/table` | the real table over `features/table/dev/fixture.ts` (a Commander game, about 40 permanents per seat, an attack, a stack, a log), answered by `fixtureSession` (`dev/devGame.ts`); parameters set the seats, board, mode, step, a prompt (`DEV_PROMPTS`), an effect (`fx`, and an Effects button in the top bar's tool slot `bar-tools`, in its flow so it covers no control), stops, real pictures (`cards=real`), scenes (`dev/*Scene.ts`) a boss fight (`boss` minions, rules from `dev/bossContent.ts`, the boss's side attacking every hero: `withBossAttack`; `spirit=1` makes the viewer a Spirit with no permanents or hand, `bare=1` empties every board), boards of a size (`permanents`, 8 to 60 a seat), two teams (`teams=2v2|2hg`) the result page (`result=won|lost|draw|team`, `dev/endScene.ts`) and the layout script (`script=layout`, [Holding still](#holding-still)) |
| `/dev/lobby` | the lobby over made-up decks (`dev/deckFixture.ts`): seats, ready, away, me (0 is the host), visibility, invites, format, rules, account, decks, list, detail, mode (`two_headed_giant` or `teams`) |
| `/dev/builder` | the real builder over `builder/dev/fixture.ts` and in-memory servers; `deck` picks the case (`mixed`, `manual`, `verified`, `reads`, `drafts`, `changed`, `unchecked`, `partners`, `refused`); `cards=real` searches a running server |
| `/dev/accounts` | the real Accounts page as the admin over an in-memory list (`admin/dev`); `many=1` lists thirty friends, `names=long` gives 32-character usernames |
| `/dev/precons` | the real precon page over `precons/dev/fixture.ts` (every check state); `view` (`list`, `empty`, `loading`, `error`, `unavailable`), `account=1`, `play=refused` |
| `/dev/unvalidated` | the real not-validated page over `decks/unvalidated/fixture.ts`, signed in; `view` (`all`, `deck`, `clean`, `none`, `loading`, `error`, `unavailable`, `failed`, `reads`) |
| `/dev/read` | the real review screen over `reads/dev/fixture.ts` and `reads/dev/checkFixture.ts` with one wording-only offer, signed in; `view` (`deck`, `precon`, `all`, `mine`, `done`, `loading`, `error`, `stale`, `dialog`) |
| `/dev/read-bulk` | the wording-only page over `bulk-reads/dev/fixture.ts` |
| `/dev/support` | the real Card support page, signed in, over `cardSupport/dev/fixture.ts` (a month of snapshots, every feed kind, about 1,000 missing cards); `view` (`full`, `empty`, `loading`, `error`) |
| `/dev/decks` | the real Decks page, signed in, over `decks/dev/fixture.ts` (every marker, an illegal deck, partners, a long name, an empty deck) and deck groups in memory; `view` (`groups`: three groups, one folded, a deck in two and one in none; `list`, `empty`, `loading`, `error`, `unavailable`) |
| `/dev/play` | the real Play page over `browser/dev/fixture.ts` (open, Commander, by hand, house rules, full, running, seated, a long host); `view` (`list`, `many`: forty more with the filters, `empty`, `loading`, `error`), `account=1` (two games to continue); a Join is refused as full |
| `/dev/replay` | the real replay page over `replay/dev/fixture.ts`; `game` (`duel`: the recorded two-seat game of the protocol fixture; `commander`: the dev table's four-seat board), `step` (a number or `last`), `view` (`game`, `loading`, `missing`, `signed-out`, `offline`, `broken`) |

## Testing

- vitest on jsdom: `scripts/check.sh web`, or `pnpm test` in `web/`.
- Clock budgets and timeouts go through `scaled(ms)` (`test-utils/loadFactor.ts`): times `1 + load / cores`, at most `MAX_LOAD_FACTOR` (12); `MTG_LOAD_FACTOR` sets it, `MTG_STRICT_PERF=1` keeps the numbers as written.
- A speed budget counts CPU time: the test thread's in vitest (`cpuMs`, `test-utils/cpuTime.ts`), the page main thread's in e2e (`mainThreadMs`, `e2e/mainThread.ts`), after a warm-up and the best of three. A timeout around it only catches a hang.
- A timer test never sleeps: it runs on a fake clock (`installFakeClock`, `settle(ms)`, `flushFakeClock` in `test-utils/fakeClock.ts`) or waits with `waitFor`/`findBy` on the state it asserts.
- `src/test-utils` has the fakes (`FakeNetwork`, `FakeTimers`, `startSession()`), the Rust-generated `transcripts` (`transcript.test.tsx`) and the harnesses `renderGame()`, `renderTable`/`renderLiveTable` (laid out for `TEST_VIEWPORT`; jsdom has no layout, so sizes are faked) and `renderApp`. A new prompt copies `Priority.test.tsx` and `PriorityLive.test.tsx`.
- Screenshots: `node scripts/ui-shot.mjs <url> <out-prefix>` over a dev route; `--theme dark|light`. Pages other than the table read their width at mount, so shoot one width per run.
- Layout audit: `node scripts/ui-audit.mjs <url or /path>... --base <dev server>` measures pages in Chromium (`CHROMIUM_PATH`) with the rules of `layout.spec.ts` and exits 1 on a failure; it needs Node 22.18 or newer.

### End-to-end

`pnpm e2e` (`playwright.config.ts`) starts `cargo run -p mtg-server` on port 8301 (no `DATABASE_URL`: the in-memory store and built-in demo decks; `MTG_DWELL_MS=0`) and `pnpm build` plus `vite preview` on 5301, new for every run.

- `E2E_SERVER_PORT` and `E2E_WEB_PORT` override the ports (`e2e/ports.ts`); the dev server for `/dev/table` listens on `E2E_DEV_WEB_PORT` (web port plus 1000). `E2E_REUSE=1` keeps running servers; `E2E_TRAIL=1` prints every answered decision.
- `e2e/seeds.ts` gives each server an engine seed (`MTG_SEED`, [server.md](server.md#configuration)); a failed Commander or precon run attaches `seed.txt`; `E2E_SEED=<n>` replays one.
- Every spec imports `test` and `expect` from `e2e/test.ts`, which closes each browser context it opened.
- A page that takes clicks keeps one window size from its first frame: a spec that checks several sizes uses a page of its own (`fitsOnItsOwnPage`), one that plays opens its contexts at its size (`createAndJoin(…, viewport)`), a swept live seat continues in a new page (`reseat`), and a press after a resize goes by keyboard (`afterResize`).
- A failed test keeps its trace in `web/test-results/<test>/trace.zip` (`pnpm exec playwright show-trace <zip>`).
- On NixOS set `CHROMIUM_PATH` to a Nix-built chromium (`CLAUDE.md`).
- `full-game.spec.ts` (`driver.ts`) plays both seats through the real UI: a seat waits for a new `data-decision-id`, reads its legal cards (`data-highlight="legal"`) and answers with real clicks, no sleeps (`pressShown` for fanned piles). A window is idle (`isIdle`) when nothing but lands is legal. `driver.spec.ts` holds the helpers.
- `fit.spec.ts` sweeps the six sizes of [ui-design.md](ui-design.md) and more, down and back up, over a real game and `/dev/table` from 2 to 40 seats in both themes: no page scroll, every region in the window, the hand, primary button, your life and a way on in view; a boss fight's pods and lanes stay whole.
- `decision-home.spec.ts` measures the strip, the homes and the board rows at 1400x900, 1280x720 and 390x844 for thirteen decision kinds: one home each, answers in view, the dock never scrolls, nothing else moves; on a phone the payment sheet is at most 330 px.
- `dock-stable.spec.ts` watches the controls dock frame by frame through the layout script and every pace control; `pod-stable.spec.ts` samples every pod and tile across device pixel ratios and resizes.
- `combat-clicks.spec.ts` declares attacks and blocks by clicks at two and four seats; `combat-forecast.spec.ts` checks the forecast in every mode; `keyboard-turn.spec.ts` walks a turn by keyboard at 1600x1000 and 390x844.
- `dev-pages.spec.ts` holds `/dev/decks`, `/dev/play` and `/dev/replay` to the layout rules; `ux-fit`, `ux-flow` and `playtest-fit` hold single defects; the other specs hold the feature they name. `bank.spec.ts` needs `E2E_ACTIVE_SECS` (and `E2E_EXTENSION_SECS`, default 4).
- `header-fit.spec.ts` holds the header of a guest, an account and the admin from 1920 to 360 px: nothing cut, every tab in the row or under More (none under More from 1280 px).
- `reach.spec.ts` (`reachAudit.ts`, `SCREENS`) is the reach gate over 27 screens (zoomed laptops, high-DPI, ultrawide, tablet and phone both ways): every control drawn is at least 90 % inside the window and its clipping boxes and a press lands on it; no text cut by a box that neither scrolls nor ellipsizes; no sideways scroll. Board and hand cards are judged by the fit specs (`TABLE_CARDS`); deliberate layers cover nothing (`OVERLAYS`).
- `layout.spec.ts` is the layout gate of [ui-design.md](ui-design.md) (Definition of done): every page without an account and the dev routes for the others, in both themes at the six sizes and `EXTRA_SIZES` (`layoutAudit.ts`: `measure`, `problemsOf`): no sideways scroll, no text under 12 px, no lane over another, every primary action in the window and uncovered; a page that fits never scrolls down from its `fitsFrom` width. `exempt` names what is cut on purpose; under a decision sheet the stops judge it open and folded. A stop with `shots` is screenshotted into `E2E_SHOTS_DIR`. Two tests feed it pages that break and keep every rule.
- Database specs need `E2E_DATABASE_URL` (a scratch database); the config then starts a second server (8302) and preview (5302), and without it they are skipped. `accounts.spec.ts` (Decks, My games and the builder through `layoutGate.ts`) needs card data (`mtg-cli ingest`, or `create database … template magic`); `admin.spec.ts` marks the owner admin with `psql`; `settings.spec.ts` needs no card data. The accounts server runs with `MTG_REGISTER_PER_IP=10000` ([server.md](server.md#configuration)).
- Card-data specs (`mtg-cli ingest` and `compile`): `precon-game.spec.ts` (precons through the UI to turn 9, four seats to turn 6), `commander-four.spec.ts` (four precons at 12 life, `E2E_LIFE`, on a pinned seed until `E2E_TURN_CAP`; `E2E_DECK=owner` uses `crates/mtg-testkit/tests/fixtures/decks/owner.arena.txt`), `delves.spec.ts` (a delve to its first loot through `MTG_TEST_HOOKS`), `card-prefetch.spec.ts` (a seat's page never asks for a card only the other deck holds) and `by-hand.spec.ts` (the by-hand mark and `h` at 1440x900 and 390x844).

```sh
docker compose exec db psql -U magic -c 'create database magic_scratch template magic'
E2E_DATABASE_URL=postgres://magic:magic@localhost:5432/magic_scratch pnpm --dir web e2e e2e/accounts.spec.ts
docker compose exec db psql -U magic -c 'drop database magic_scratch'
```

To try the account screens by hand, run the server on that database (`DATABASE_URL=… MTG_BIND=127.0.0.1:8318 cargo run -p mtg-server`) and the dev server in front of it (`MTG_SERVER_URL=http://127.0.0.1:8318 pnpm --dir web dev --port 5318`). `ui-shot.mjs` cannot set a cookie, so a signed-in page needs Playwright.

## Conventions

- Cards the engine plays only in part (Partial, Manual or Stale) are "played by hand" everywhere, in the words of `lib/byHand.ts`; a card's mark keeps its support state's name, and a Read card runs whole, so it is never "played by hand" (`runsWhole`, `ON_A_READ`). `lib/byHand.test.ts` fails on any other spelling in the sources and specs.
- The words a player reads spell "color" the American way, as the rules, cards and deck issues do (`spelling.test.ts`); identifiers keep theirs.
- Server-held state is shown, never predicted: ready, yields, stops and Full Control change on screen only when the server says so.
- Colour never carries meaning alone, and live regions are polite. A row of cards, a ladder row or a list is one tab stop (arrows, Home, End); a control that must keep focus when it cannot act is `aria-disabled`, not `disabled`.
- Every animation sits inside `@media (prefers-reduced-motion: no-preference)`, and a CSS test per stylesheet (`*Css.test.ts`) fails when one leaves it; under `reduce` an effect is a still highlight, the clock bar is not drawn, the turn banner only fades, and phase themes, the focus board and the tab title change without motion. JS reads `useReducedMotion` or `prefersReducedMotion`.
- Colours are tokens with a light and a dark value (`tokens.test.ts` checks their contrast); Tailwind class names are written whole so Tailwind can see them.
