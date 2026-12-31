# Web client

The browser client: game creation, lobby, table, decision prompts and accounts, on the wire contract of [protocol.md](protocol.md) and the transport of [server.md](server.md). The UX principles and design rules are in [ui-design.md](ui-design.md).

| Topic                                                       | Section                                                                                        |
| ----------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| Add a page, keep a chunk in its budget                      | [Stack and layout](#stack-and-layout)                                                          |
| Page widths, buttons, theme, header, crashes                | [Design system and shell](#design-system-and-shell)                                            |
| Sockets, the store, what a message does, reconnecting       | [Data flow](#data-flow)                                                                        |
| Quick game, create form, seat links, house rules, lexicon   | [Create and game pages](#create-and-game-pages)                                                |
| Choosing a deck, Ready, teams                               | [Lobby](#lobby)                                                                                |
| Sizes of the table's regions, seat shapes, folded lands     | [Regions and breakpoints](#regions-and-breakpoints)                                            |
| What a pod says                                             | [Pods](#pods), [ui-seat.md](ui-seat.md)                                                        |
| The strip, the controls dock, the hand, log and chat        | [Strip and controls dock](#strip-and-controls-dock), [Hand and side area](#hand-and-side-area) |
| Opening hands, end screen, playing again                    | [Opening and end of a game](#opening-and-end-of-a-game)                                        |
| Marks on a face, the card preview, reading a card           | [Card faces](#card-faces), [Preview and reading](#preview-and-reading)                         |
| Pictures, prefetch, zone lists, symbols in text             | [Card images](#card-images), [Lists, chips and symbols](#lists-chips-and-symbols)              |
| Acting by hand                                              | [Manual menu](#manual-menu)                                                                    |
| Why a card has its size, why nothing moves                  | [Fit and grouping](#fit-and-grouping), [Holding still](#holding-still)                         |
| Add a prompt, where a question stands, one kind of decision | [Prompts](#prompts), [Prompts by kind](#prompts-by-kind)                                       |
| Combat lines and forecasts                                  | [Combat overlay and previews](#combat-overlay-and-previews)                                    |
| Animations, reveals, dice; turn banner; sounds              | [Table feedback](#table-feedback), [Turn cues](#turn-cues), [Sounds](#sounds)                  |
| Pass buttons, yields, stops, clocks, keys                   | [Pace controls](#pace-controls)                                                                |
| Replay viewer                                               | [Replays](#replays)                                                                            |
| Sign-in, decks, builder, precons, admin pages, tournaments  | [Accounts and games pages](#accounts-and-games-pages)                                          |
| Delve pages and the boss table                              | [Delves](#delves)                                                                              |
| Card review, lessons                                        | [Reviewing cards](#reviewing-cards), [Learn](#learn)                                           |
| Look at a screen without a server                           | [Dev routes](#dev-routes)                                                                      |
| Write a test, run Playwright, screenshots                   | [Testing](#testing), [End-to-end](#end-to-end)                                                 |
| House style of the client                                   | [Conventions](#conventions)                                                                    |

## Stack and layout

React, Vite, Tailwind, shadcn/ui on Base UI, TanStack Router and zustand. Commands are in `CLAUDE.md`.

- Pages live in `src/features`, one folder per area; `src/routes` only picks them. The Vite plugin rewrites `routeTree.gen.ts` on `pnpm dev` and `pnpm build`; commit it with the route change.
- `src/net` (REST, socket) and `src/play` (session, store) hold the client. `src/components` has the shell and the pieces pages share; `src/components/ui` is shadcn (`pnpm exec shadcn add <name>`) and is edited to the tokens. `src/protocol` has the ts-rs bindings and the transcripts Rust writes.
- Each page is a chunk of its own (`autoCodeSplitting`), fetched while the pointer rests on a link to it (`routerOptions.ts`). React and the router sit in a `vendor` chunk whose name survives a release.
- What one visit loads together is one chunk (`vite.chunks.ts`): `app` on every page, `common` for Play and a game, `kit` and `cards` for what other pages share with a game and the table, `game`, `table`, `quickplay`, and `words`, `telling` and `later` for what the table loads right behind itself: shared with other pages, with a replay (the words of an event) and not at all.
- The page itself names the files its address needs in stages (`vite.preload.ts`): what opens the socket, then the table, then its later parts. Play loads the table ahead once it stands, not on Save-Data or 2G.
- The build preloads the Latin font and writes a level-9 `.gz` beside each text file for nginx.
- `bundleBudget.test.ts` holds each chunk and each first visit to a budget in kB and files. What the first page does not need stays out of the entry: a dev page reads its search behind `import.meta.env.DEV` (`unreadSearch`), a module it imports runs no call as it loads (the build keeps such a module whole), and a page tour loads with its first stop (`PageTourHost`).
- `DeckRow` is memoised on stable props, and a row off screen is not laid out (`content-visibility: auto`).
- The dev and preview servers proxy `/api` and `/ws` to `MTG_SERVER_URL` (default `http://127.0.0.1:8080`) and keep the browser's `Host`, which the server's Origin check compares with the page's `Origin`.

## Design system and shell

Roles, scales and rules are in [ui-design.md](ui-design.md) (Design system). `src/index.css` holds the tokens as CSS variables that `@theme inline` maps to Tailwind classes; the `dark` class on `<html>` swaps the colours.

- `PageShell width` is one of the page widths of [ui-design.md](ui-design.md) with the gutters and sets no `max-w` of its own (`pageWidths.ts`). Play, Precons, Decks, My games, Stats, Create and the lobby are `wide`; the builder is `wider`; game over `page`; sign-in and register `narrow`.
- `Button` `loading` shows a spinner and ignores presses while staying focusable (`aria-disabled`). `Sheet` is a non-modal dialog (full width on a phone, 24 rem from `sm`) that only Escape or Close shuts. `Loading` is a polite status at once and the skeleton after 300 ms (`useAfterDelay`). An error is an `Alert` with an icon, a title and a Retry where retrying works.
- Press and hit areas (`src/feel.css`, [ui-design.md](ui-design.md) Feel; `feel.test.tsx`): the squash of every `button` sits in the base layer, so a button's own utilities win; `press` adds the colour transitions. `hit-area` grows a control to 44 px under a coarse pointer with an `::after`, never the layout; `--hit-shift` moves the area away from a neighbour.
- Theme (`hooks/useTheme.ts`): `light`, `dark` or `system` in `localStorage` (`theme`), following `prefers-color-scheme` and other tabs and surviving missing storage or `matchMedia`. A script in `index.html` sets the `dark` class before the first paint (`themeScript.test.ts`).
- `components/AppShell` frames every route: a skip button that focuses `main` (a `#main` link would replace a game address's seat token), the header, `AuthNotice`, `OfflineNotice`, then `main`.
- The tabs (`components/NavTabs`, `navFit.ts`) keep the first that fit and put the rest under a More menu, where the rare ones (Learn for an account, Review cards) stand at every width. They are measured from a hidden copy of the row, so the row never scrolls or cuts a tab. Review cards carries a badge of the account's cards waiting for a read (`useToReadCount`), hidden at none.
- Crashes (`main.tsx`): `net/clientErrors` sends a report (route pattern, build tag `VITE_BUILD`, the table's mode and window size; no query, token or cookie; each error once, five per page). `CrashBoundary` and the router's error component show `CrashScreen`, a calm message with Reload, instead of a blank page. The reporter loads only after a crash, outside the entry.
- `useFullBleed` (`components/appChrome`) draws no header and holds the root to the window with `overflow: clip` (the game table), as the table section does, so neither a focus nor a scroll into view can move the page under a dialog.
- `useFitWindow` holds the root to the window, so the page scrolls one region inside itself (Play, My games, Precons, game over). Decks and the builder do the same with a height of their own from `sm`, down to a least height (Decks 32 rem, the builder 40 rem) below which the page scrolls.

## Data flow

- `net/api.ts` checks REST bodies at runtime; a failure is an `ApiError` with a code of `crates/mtg-server/src/api.rs` or a local `unknown`, `network` or `bad_response`. `net/parse.ts` `parseFrame` is the only door from the wire (JSON, known `type`, required fields, 1 MiB cap); garbage is a `FrameError`, never a throw.
- The game browser calls of `net/api.ts` reject with a `LobbyError {code, status, retryAfter, issues}`, worded by `describeLobbyError` (`net/lobbyErrors.ts`). `listLobbies(previous)` sends the `ETag` and on a 304 resolves with that very object. A seat token goes in `Authorization: Bearer` beside the session cookie, so a call with no token acts for the signed-in user's own seat.
- `net/socket.ts` `GameSocket` sends `Join` first and once per connection. `net/pacer.ts` holds sends to a burst of 30, then 15 a second; the server allows 40 and 20 and closes a socket over it with 1008.
- `play/view.ts` holds pure ports of `StateView::apply`; unchanged objects, players and zones keep their identity. `play/session.ts` `createSession({game, token, name})` owns the socket, applies the client rule of [protocol.md](protocol.md) and writes the zustand store (`play/store.ts`) that screens read with `useStore(session.store, selector)`.

The session's rules:

- A Snapshot sets the base and `seq`; its log fills what the page lacks or holds differently (`mergeHistory`), the due lines take only the events the page has not met (`dueLinesAtSnapshot`), and a `rewound` one replaces what the page holds from the log's first position on. A batch whose `from_seq` is not `seq` (or any batch but the one at 0 while there is no view) sends one Resync; nothing is applied and decisions are ignored until the next Snapshot.
- A `Decision` replaces `pending`. `answer()` sends once per decision id; a Snapshot or a lost connection forgets answered ids, so the server's repeat can be answered. An `Internal` error with an answer in flight asks for a Resync, and a Resync refused with `Unfinished` goes out again after a second.
- `GameOver` sets `result` and makes a later close final. `StaleDecision` and `IllegalAnswer` give a notice and a Resync (a pass that came late, as when a teammate acts first in a shared turn, only the Resync); an `IllegalAnswer` with `refusal` says why in the card's sentence (`features/table/whyWords.ts`, `refusalNotice`). `BadMessage` and `Internal` only a notice. `Unfinished` shows the server's sentence and lets the same decision open its prompt again.
- `Working` sets `working`: `game/WorkingNotice` says "The table is working on a long move…" and, once it is given up, for 8 s that it was taken back, in the lobby and floating under the table's top bar for players and spectators alike (`e2e/long-move.spec.ts` holds it inside the window and off the prompt at 1400 and 390 px).
- A wrong token is a refused upgrade, which a browser reports as 1006, so the client retries forever.

| Close or message                                                        | Socket status                                                                                                                               |
| ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| 1001, 1006, 1013 and any code not listed below                          | `reconnecting`: retry after 250 ms doubling to 15 s, less up to 50 % jitter; a Welcome resets it                                            |
| 4000                                                                    | `replaced`, no retry; `connect()` takes the seat back                                                                                       |
| 4001                                                                    | `stopped`, notice "You were removed from this game."                                                                                        |
| 4002                                                                    | `closed`, notice "The host closed this game."; the lobby ended                                                                              |
| `EndedByAdmin`, 4003                                                    | `closed`, notice "Ended by an admin: <reason>" ("Ended by an admin." without one) as the page title; the session drops the pending decision |
| 1000, 1002, 1007, 1008, 1009; `Error` UnsupportedVersion or UnknownGame | `stopped`, reason in `notice`                                                                                                               |
| any close after `GameOver`                                              | `stopped`, no notice                                                                                                                        |

## Create and game pages

- `/` (`browser/PlayPage`): the one filled button plays the last deck again (`PlayDeck` `wide`, `useQuickPlay().last`; Quick game when there is none), beside it Create game and "Join with a code", below them the open games of `GET /api/lobbies` as cards (`OpenGameRows`). On a phone the first Join is on the first screen however many games there are.
  - `useOpenGames` polls 5 s after each answer with the `ETag`, pauses while hidden and keeps stale rows dimmed. `useJoinGame` runs one Join at a time (a guest names itself in `GuestJoinDialog`) and opens `/game/$gameId#seat=n&token=…`.
  - `ContinueGames` links the signed-in user's newest two running games and lobbies. Until the listing answers, the links of the last one keep their place (`games/openGames.ts`, `magic.openGames`), so the list below does not move.
- Play on a deck (`PlayDeck` on a deck row, a precon and the builder's `SaveBar`): `useQuickPlay().start(deck, opener)` makes the game at once against the opponents of the last quick game (`loadChoice`), and the narrow button beside it opens the dialog. The first time, for a guest without a name, and with the reason when a game could not be made (`failed`), Play opens the dialog.
- Quick game (`features/quickplay`): `QuickPlayDialog` asks whom to play (bots or friends), how many and, against bots, how strong. The choice is remembered (`magic.quickPlay`), as is the deck (`magic.quickPlay.deck`; an own deck only while the account has it). The deck sits in seat 1 of `POST /api/games`.
  - Against bots `lib/startOnArrival.ts` has the lobby press Ready by itself, once and only after the server's roster shows the seat's deck; with friends the lobby waits.
  - While a game against bots starts by itself the page shows no lobby (`GameStarting`); the lobby returns after 5 s or when the seat holds no deck.
- `JoinWithCode` and `/join/$code` (`JoinCodePage`): the box checks the code (8 symbols, any case, spaces and hyphens allowed). The link of a game that has started brings an account back to its seat and offers everybody else Watch, then Play.
- `/new` (`create/CreateGamePage`, `CreateForm`): seat count 2 to `MAX_FORM_SEATS` (256); the request holds only the creator's seat. `BotsField` sets how many later seats bots play (`botsOf`; a Commander bot takes any playable precon but your own, all as likely, `pickBotPrecons`). `AdvancedOptions` (Normal, no bots) names and decks every seat. `create/form.ts` repeats the server's checks; `create/apiErrors.ts` words every `ApiError` code.
- Teams (`lib/teams.ts`, pure) is the one module for team play, from the default teams (`defaultTeams`, as the engine's `Teams::even`) to the start check (`teamsProblem`) and the winners.
- House rules (`lib/houseRules.ts`): one `RuleSpec` per rule for the form, the lobby (`LobbyRules`) and the table (`TableRules`). An empty field keeps the format's rule, so the request carries only what was filled in; `describeRules` names the differences. Take-backs are on by default (only off is sent), the blocker timer off, Timers Relaxed (`RuleInput.blank`; Quick and Off sent); `HANDICAP_FIELDS` sets life and hand per seat.
- Rules lexicon (`lib/glossary/`): `TERMS` gives every keyword, ability word and rules term a one-line reminder; `glossary.test.ts`, `vocabulary.test.ts` and `engine.test.ts` fail on an engine name, enum variant or common counter kind without words. `KeywordText` marks terms with a popover, rules terms only from `MARKED_RULES`.
- Help (`HelpMenu`) opens the lexicon and the table tour ([tutorial.md](tutorial.md), Table tour), which starts once per browser (`table-tour`), never under automation or tests (`TableOptions.tour`).
- `/game/$gameId#seat=<n>&token=<token>` (`game/GameRoute`) reads the fragment from the raw `location.href`. A seat token lives only in the fragment; `SeatLinkRow` prints it only inside a `data-share-link` anchor and `test-utils/leaks.ts` scans for it elsewhere. `lib/invites.ts` keeps the host's links and code in `sessionStorage` for the first paint; `useHostInvites` asks the server for them in a tab that has none (`GET /api/games/{id}/invites`).
- `/watch/$gameId` (`game/WatchRoute`, `WatchPage`): a signed-in visitor watches over `/ws/{game}/watch` from the side they choose (`features/table/watching/`; `play/watchSide.ts` keeps it for the tab). A side change is applied with its snapshot, so the table never shows one side's cards under another's name. Players have `SpectatorCount`, `WatchedNotice` and `ShowHandSwitch` ([watching.md](watching.md)).
- `game/GamePage` makes one session per (game, seat, token) and connects one microtask after mount, so StrictMode opens one socket. Without a seat link a signed-in user's upgrade cookie picks the seat. `game/gameContext` gives `useGame()` and `usePlay(selector)`; `GET /api/games/{id}` is polled every 3 s in the lobby.

| Store                               | Screen (`connectionOf`, `game/connection.ts`)             |
| ----------------------------------- | --------------------------------------------------------- |
| no seat link and not signed in      | `SeatLinkMissing`; no socket                              |
| `phase` over                        | `GameOver`                                                |
| `status` replaced or stopped        | `ConnectionNotice` with a button to connect again         |
| `status` closed                     | `ConnectionNotice` with Back to Play and Create a game    |
| never welcomed                      | "Connecting to the game…"                                 |
| `reconnecting`, `attempt` below 5   | "Connection lost. Reconnecting… (attempt N)"              |
| `reconnecting`, `attempt` 5 or more | "Cannot reach the game" and "Try again now"               |
| welcomed                            | `Lobby` while `phase` is lobby, `GameTable` while playing |

## Lobby

- The `Lobby` message is kept whole as `lobby` and dropped when the connection goes or the game starts. `game/lobbyModel.ts` (pure) makes the rows, the REST lookup standing in before the roster.
- A polite live region announces changes (at most three). `VisibilityToggle` keeps a new value until the lookup agrees (`useVisibility`). From `COMPACT_LIST_FROM_SEATS` (13) the seats scroll in their own box.
- Every named seat shows its deck by name, with its format where it is not the table's and a count of cards played by hand where there are any, never a card name (`LobbySeatRow`, `deckWords.ts`).
- **Lobby layout**: a `wide` page, one column under 1000 px and two from it.
  - Left (`lobby-game`): title, house rules, visibility, the seats on the first screen at 1400 × 900, one line that counts who is ready and names who is waited for, the invite (`CopyInvite` beside the title copies the link; `JoinInvite` below holds link and code; never for a guest), Close or Leave last. A tournament match has no player host.
  - Right (`lobby-deck`): "Your deck" and `ReadyBar`, sticky at the bottom on a phone.
  - A phone fits it in two screens: a deck taken folds the list behind Change deck, and the open list scrolls within a third of the page. In a window up to 700 px high a whole deck tile and "Use this deck" stay in view.
- `DeckChooser` is on until the seat is ready: a listbox (`DeckList`, `DeckOption`, `deckEntries.ts`) in tabs, filtered by format, with search, sort (`deckSort.ts`), pictures loaded in view four at a time (`imageQueue.ts`), starred precons (`useFavourites`) and collapsible deck groups (`useDeckGroups`); beside it stands `DeckPreview` with the table's verdict (`useVerdicts`) and "Use this deck".
  - One press on a row takes the deck; the arrow keys only select it, and Enter or the button takes that one. On a phone a press on the deck already taken opens its cards.
  - `RandomDeckChoice` offers "Random precon" and "Random from my decks" (by group); `DecksRevealed` tells the chat what was drawn.
- List cache (`net/listCache.ts`): decks, groups, starred precons and precons share one stale-while-revalidate query client (reused within ten seconds). The account's lists are forgotten when who is signed in changes (`forgetAccountLists`); a precon list marked `judging` is read again every `JUDGING_RETRY_MS` (5 s). `AppShell` warms them 1.5 s after sign-in (`usePrefetchChooserLists`).
- `features/decks/preview` is the shared deck preview (`DeckPreview`), over a saved deck, a precon or a draft.
- `useDeckChoice` sends one `api.chooseDeck` at a time; of the decks pressed meanwhile the last follows it. 422 `deck_blocked` is the one refusal; legality never refuses: the owner sees why the deck is not legal (`LegalityWarning`), every seat the count (`SeatDeck.warnings`).
- `ReadyBar` holds the Ready button (always in the window) and follows the server's roster; a reconnect sends no Ready.
- Teams: `TeamColumns` groups the seats by team; the host's select on any seat and a player's on their own call `PUT /api/games/{id}/seats/{n}/team` through `useTeams`, which holds the new teams until the roster agrees, names what blocks the start (`teamsProblem`) and restores them on a refusal.
- `useLobbyControls` sends one call at a time. Remove is offered on each taken seat but the host's and this tab's. `LobbyQuestion` (`lobbyQuestions.ts`) asks before Close, Leave and Remove with the safe answer first.

## The table

`features/table/GameTable` takes no props: it reads with `usePlay(selector)` and starts from `TableOptionsContext` (`mode`, `focus`, `effects`, `effectsSlow`, `cues`, `viewport`; set only by the dev route and tests). The table is exactly the window high and never scrolls the page.

Teams (`table/teamLife.ts`, `useSeatTeam`, over the view's `house_rules.teams`): in Two-Headed Giant the active player's teammate shares the turn (`isActiveSeat`, `isYourTurn`, the sorcery window, the pass words, the turn cue; "Ann & Bo's turn", `turnTeammate`) and the team holds priority together (`PriorityView.team`, `priorityHolders`, `holdsPriority`). `SeatPanel` and `SeatTile` add `TeamBadge` and `data-team`, and the team's first seat shows the shared life (`data-shared-life`). During the opening hands under shared team turns `TeamConsult` (in the opening list, on a phone in the strip) opens a lazily loaded `ConsultPanel` for each teammate still deciding (`consultable`; a team that declares after the starting team reads "declares after Team 1" in the opening list, `declaresAfter`) with their hand, Suggest keep, Suggest mulligan or the owed cards picked; the teammate reads the advice still fitting their decision (`currentAdvice`) beside Keep and Mulligan, and Use suggestion beside Confirm picks its cards. A hand the view lists of another seat (a teammate's under `team_hands`, any under open hands; `shownHandOf`) is a Hand chip opening `ZoneDialog` zone `hand`, never playable. A board without a pod (a Delves hero's frame, a phone's board under a tile) carries the same zone chips at its top (`BoardZones`).

### Regions and breakpoints

`TableGrid` is one grid in a root that clips (`h-dvh overflow-hidden`). Each region is a cell with `min-height: 0` (`data-area`); a zone that cannot fit scrolls inside itself with an edge fade (`fade-scroll`, `useEdgeFade`). The notices (`data-slot="table-notices"`) float under the top bar.

| Region   | Content                                                                              | Size                                                                                                                                                                                                                                              |
| -------- | ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| bar      | home, turn badge, the side sheet's button (S, XS), table menu                        | 44 px; 32 px on a phone on its side                                                                                                                                                                                                               |
| shared   | one status line: stack chips, the waiting line, priority, the combat key, the ticker | `STRIP_PX` 36; `STRIP_PHONE_PX` 28                                                                                                                                                                                                                |
| own      | your pod and battlefield                                                             | the board split                                                                                                                                                                                                                                   |
| hand     | your hand                                                                            | `HAND_CLAMP` `clamp(104px, 16dvh, 200px)`, grown for extra rows up to 23 dvh; on a phone lowered toward the peek row `HAND_PEEK_PX` (56) so the boards keep `PHONE_BOARDS_PX` (360), the cards sinking under its edge (`phoneHandPx`, `handSink`) |
| controls | Stops, take-backs, the passing line, the decision, the pass buttons                  | bottom right, at least 288 px, else what the hand's row leaves up to 480 px (`controlsWidth`); a phone's decision bar `DECISION_BAR_PX` 164                                                                                                       |
| side     | Commands, Log, Chat, Stack                                                           | by breakpoint                                                                                                                                                                                                                                     |

| Breakpoint | Width        | Side area                                                                                                        |
| ---------- | ------------ | ---------------------------------------------------------------------------------------------------------------- |
| XS         | under 640    | a sheet from the top bar; the phone layout                                                                       |
| S          | 640 to 1023  | a sheet from the top bar                                                                                         |
| M          | 1024 to 1279 | a 44 px rail; a tab opens a 320 px panel over the table                                                          |
| L, XL      | 1280 up      | a column of 18 % of the width, 272 to 304 px, or the rail where the viewer folded it (`sideFold.ts`, `mtg.side`) |

- `layout.ts` (pure) holds the sizes: `regionSizes`, `sidePanelRows`, the grid templates (`layoutRegions.test.ts`), `chooseMode`, `arrangeSeats` and `planTable`.
- Mode: grid for 2 to 4 seats unless a board column would be under 280 px (`gridColumnWidth`), else focus; the menu overrides it. Seats are unlimited: compact cards from `COMPACT_FROM_SEATS` (8). Focus draws a tile per opponent and one large board that follows the turn until a tile is chosen, cross-fading (`useBoardFade`).
- Seats (`SeatPlan.shape`): `duel` is a wide board beside a pod column (`podColumnPx`); `columns` (3 or 4 seats) put a three-line pod over each framed board at the one card size the tightest board allows (`gridCard.ts`), a seat that left a thin strip (`left-strip`); `focus` is the tile strip over one board. On a phone a pod is its name line over one row of figures (`oneRow`).
- **Lands fold** (`landFold.ts`, `LandSummary`, `landPrefs.ts`; `TableOptions.foldLands`): every grid and phone board carries the lands chip ("Lands 7", tapped count, "Hide lands"; its sign alone in a narrow pod while open), and the menu's "Show lands" (`mtg.lands`) turns every board.
  - A desktop grid shows lands. A phone folds them, as does a grid of more opponents than one row of frames (`crowdFoldsLands`).
  - Such a grid, or a table whose two board rows cannot each hold a frame of `WRAPPED_POD_FRAME_PX` (260), keeps each opponent's pod to one line (`gridPodsOneRow`). The choice reads the room of both rows, which the split it leads to does not change.
  - A folded lands lane opens for its chip or a prompt beyond priority that marks a land (`promptKey`); `useBoardSplit` counts no folded lands.
- **Enlarged board** (`boardZoom.tsx`): a grid opponent's enlarge button draws that seat alone over the opponents' row; the button, Escape, a press outside or a decision other than priority closes it.
- **Board split** (`boardSplit.ts`, `useBoardSplit`): `splitBoards` takes the largest card at which your lanes and every opponent's at `THEIR_SCALE` (0.8, at a grid `GRID_THEIR_SCALE` 0.85) of it fit, each row keeping `MIN_ROW_SHARE`.
  - Your row keeps a snug pod's height (`ownPodFloor`) and, at a grid, your creatures at `OWN_CROWD_PX` (60) first. The opponents' row keeps a pod column, a row of cards (`BOARD_KEEP_PX`) and what their boards need at the rung they draw (`rungAtMost`); your cards grow into the rest. At a grid under `OWN_COMFORT_PX` (90) their boards step one rung down where that lifts your creatures to it.
  - The split settles in one pass (`useTheirHead`, `tableSettles.test.ts`); `gridRows` writes it as `fr` weights. 40 permanents a seat fit a duel from 1024x768 (`rowStacks.test.ts`).
- Battlefield (`Battlefield`, `CardRow`, `CardStack`): a board draws its lane fit ([Fit and grouping](#fit-and-grouping)), each lane on a faint ground (`data-lane`). A closed stack opens in place. A tapped card lies on its side in an upright box (`data-turned`). Card text is 12 px or more (`MIN_TEXT_REM`).
- Rendering: a `Card` reads only its own object and combat role and is `memo`; tapping one permanent redraws that card alone (`perf.test.tsx`).
- Hooks for tests: cards carry `data-object-id`, pods `data-seat`, regions `data-region` and cells `data-area`.

### Pods

What a pod says, in which order, and what gives way is in [ui-seat.md](ui-seat.md); `SeatPanel`, `SeatTile` and `PodParts` draw it.

- Every row is one `PodRow` of fixed height, so nothing that changes moves a row and no chip is cut. `fitRow` (`rowFit.ts`, pure) leaves out empty zones, then words that a sign stands for, then whole chips by `data-give`, which a "+N" counts; its button lists all of them with their words. A row of several lines (`lines`) fills them all before it counts. The row measures again when it or a chip changes size.
- `data-state` lists `active` and `priority`: the active seat has a 3 px inner edge (`ACTIVE_EDGE`, `your-turn-cue` for yours), a priority holder without the turn a `PriorityDot`. Emblems are effect chips (`commandCardsOf`).
- Pod column (`cornerFit.ts`, `podRoom.ts`, `SeatPiles`, `SeatCommander`): 168 px up to a 1920x1080 main area, growing in 4 px steps to 1.5 times (`podColumnPx`), the pod drawn `podScale` times as large (CSS `zoom`). `planPod` (pure) picks the parts from the column's height and the number of cards in the piles.
  - `full` has name, life, mana, commanders, piles and marks and folds the second mana line, the commanders' line and the marks' lines in that order.
  - `slim` (a boss's side, a phone on its side) is name and life over one button for every zone.
  - A note (a mulligan, a loss, a boss phase) gets `POD_NOTE_PX`.
- A seat out of the game has "Out" (`SeatOut`) in the place of its life on a pod and a tile, and the tile leads its figures with the reason (`describeLoss`).
- A tile puts first what may end the game (commander damage, poison, a nearly empty library; two of them stand as figures without the commander's name). The tile of the seat shown below says "Shown below" and leaves the figures to the pod.
- Piles (`pileRows.ts`): a column lists the cards that matter (`fitPile`), a line pod names the usable ones as chips (`PileUses`). The list itself (`ZoneList.tsx`, loaded on demand) groups what can be used first, says a graveyard's card types and, from `PlayerView.graveyard_goals`, how far it is for the cards that count it (`goalLine`), a met one with a tick.
- Commander (`commander.ts`, `CommanderChips`, `commanderLog.ts`): yours wait at the head of the hand dock (`commandersInHand`) with the tax and are cast from there. Commander damage is toned against `commander_lethal`. A line pod's tax and damage chips never shrink and write their short form ("+4", "Tymna 6/21"; `briefName`) in a pod under 28 rem.
- Satchel (`satchelInHand`, `ZoneButton` zone `satchel`): a Delves hero's earned cards (`PlayerView.satchel`) are a pod chip and wait at the head of the hand dock after the commanders.
- A Contraption deck is a pod chip after the Attraction deck; an assembled Contraption carries "Sprocket N" (`statusChips`).

### Strip and controls dock

- Shared strip (`SharedStrip`): one status line of fixed height in every prompt and between prompts, which holds no question or answer ([Prompts](#prompts)): the stack chips, the status (`waitingText`, `NothingToDoBanner`, the rewound note, `WorkingMark`) and the ticker; priority and the combat key share its end (`strip-meta`).
  - Who has priority stands there only while the game waits for a pass, never beside the seat's own question; while the server passes for this seat the line reads "Passing for you".
  - At a table of three or more each seat the server waits for wears `WaitingMark`.
  - On a phone the waiting line is the name alone, and the ticker takes up to 65 % of the strip and gives way to a spell on the stack. An empty strip is a line in the phase's colour; during the opening hands `OpeningStatus` is one line in it.
- Controls dock (`ControlsDock`): the foot is the decision's sentence over the pass buttons (portaled into `pass-slot` by `InControlsDock`), primary bottom right. The head (`dock-upper`) is one quiet line that never wraps for a button: Stops (`StopsDock`) at the right edge, and `TakeBackControls`, `GoBackControl` and `YieldIndicator` to its left.
  - The dock has one form and measures nothing to fold. Its cell keeps the hand row's height and the body (`dock-body`) fills it; the body grows upwards over your board's corner, to 70 dvh, only when a decision needs more, and your board keeps that corner free (`dockNotch.ts`, `DOCK_DECISION_PX`).
  - A phone's dock (the `compact` form, `dockLayout.ts`) is one line, the decision, the pass buttons.
  - At most five controls, each 32 px or more, 44 under a coarse pointer (`ControlsDockSizes.test.tsx`).
- Top bar and menu (`TopBar`, `TableMenu`): the turn badge is a heading naming the round (`TurnView.round`); in a narrow bar whole words go, the round first, then the step, and whose turn it is last (`badgeParts`, `piecesThatFit`).
- What stands for the table (`standing.ts`, `TableStanding.tsx`): the top bar has a sun or moon (`turn.day_night`) and a clock with the number of rules that last and triggers that wait. It opens "In effect now" with what each does (`LastingView.text`, its player named to the others), whose it is and until when, a line pointing at its cards; what holds for several players alike is one sentence. Nothing is drawn while there is nothing.
  - On a phone it is 44 px of signs without the number and its list tells the house rules too, whose button is hidden meanwhile; the turn text gives way before a button leaves the window (`e2e/bar-fit.spec.ts`).
  - The monarch and the initiative are badges at the holder's name (at the life of a panel pod); the city's blessing is a word beside the seat's name (`BlessingMark`; in the row under it where a team's badge takes that room), and the dungeon room an effect chip (`designationFacts`).
- `useTurnTitle` puts the viewer's turn in the tab title and, while the tab is hidden and a decision waits, alternates it.

### Hand and side area

- **Hand dock** (`HandDock`, `HandFan`, `handFit.ts`): whole cards in one row down to `HAND_FLOOR_PX` (68), then two or three rows of heads (`handLayout`). Under a finger the cards keep their size and each lies over the one before it, at least `HAND_TUCK_LEAST_PX` (44) of each in reach, before the line scrolls.
  - The dock grows to 23 dvh and changes rows only at a settle point (`settleNeed`: the next step or a new window size), so a draw within a step keeps its height.
  - A one-row hand lies in an arc (`fanPlace`, at most 6°, `FAN_TILT_PX` 3). A hovered or focused card rises (`HAND_LIFT`). The hand is one tab stop. A vertical wheel scrolls a line sideways (`useWheelSideways`).
  - The head (commanders, Satchel, top card; `dockLayouts`) never takes the hand's last whole card. While a decision picks among the hand (`usePickAmong`) the hand is laid out first.
- Beside the hand (`besideHand.ts`): the cards of a graveyard or of exile the viewer can cast, play or use now stand at the dock's left edge, each marked with its zone, and stay for the turn. They stand only in the room the centred hand leaves free (`besideRoom`), so no card of the hand moves or shrinks; the zone's chip lists all of them. A seat without priority sees none, and no other seat is told.
- Hand order (`handOrder.ts`, `useHandOrder`): the viewer's own, kept with the account (`UserPrefs.hand_sort`; `localStorage` for a guest); a drag or Alt with an arrow makes it Custom, kept per game in `sessionStorage` (`mergeCustom`).
- Drag to play (`handDrag.ts`, `useCardDrops`): a card carried above the dock's top edge and 40 px up (`PLAY_RISE_PX`, `dragZone`) plays a land or casts the spell on the drop, never an ability; below that the drag reorders. The board shows a dashed target (`hand-play-target`) and the card "Release to play" or "Release to cast"; a card a drop cannot play shows its reason and glides back. A finger drags after a 250 ms hold. Nothing is sent before the drop.
- Ability-only hand cards (`abilityOnlyCues`, `AbilityCue`): a card that cannot be cast now but has a play of its own (cycling, channel, ninjutsu, suspend) wears a dashed ring (`ABILITY_ONLY`) and names the play on its foot.
- Side area (`SideTabs`, `sideState`): Commands (a seat only), Log, Chat and Stack with unseen counts (the button that opens the sheet counts unread chat alone: the strip shows the stack); the column opens on the Log during play. The log (`LogPanel`, `logFold.ts`) says nothing of a round everybody passed and names who passed in one an action cut short, drops priority grants, empty steps, the game's own housekeeping (`logBookkeeping.ts`: untapping in the untap step, mana that empties, the end of combat and of effects) and what only paid for a play (`logPaying.ts`), puts what the others did since your last turn under your turn's head (`sinceTurn.ts`), and stresses an ability the game could not run and a due by-hand line. Departed cards and cards shown from a hidden zone keep their names (`play/rememberNames.ts`). A cast, a trigger or an activation is one line with its targets: that it goes on the stack is not told again, that it resolves only where another play stands between or nothing else is told of it, and what a source takes note of never. An answer names the card that asked ("Cy answers no to Hakbal of the Surging Soul"). Log, ticker and preview speak in second person (`speech.ts`).
- Chat ([chat.md](chat.md); `features/chat`, `play/talk.ts`): `ChatBox` (`ChatLines` and `Composer`) is the one chat of the side area, the watch page and the lobby (`LobbyChat`). `ChatLines` scrolls to a new line only for a reader at the end.
  - What must not redraw the table stands apart: reactions to lines are `chatReactions` in the store, apart from the lines, so one redraws its own line (`LineReactions`), and `ReactionAir` draws the reactions to the table without React from `session.onTableReaction`. `TalkLayer` (`chat/air`) lies over the table: `place.ts` finds the free stretch of a name row or of the top bar.
  - `chatCalled` in the store is the call not yet seen; `useCallNotice` sounds it and names the caller in the title, `ChatLines` clears it once it is in sight.
  - The names of `emojiData.ts` are a selection of gemoji under MIT and load with the first `:` or the picker. `chat/gif/klipy.ts` is the only code that talks to the GIF service and remembers its answers; `keptGifs.ts` holds the favourites (`favouriteGifsApi.ts` for an account, the browser for a guest) and the last used (`mtg.gifs.<account or guest>`), drawn by `OwnGifRow`. What this browser hears is `play/talkPrefs.ts` (`mtg.talk`); every place that shows talk asks it.
  - `/dev/table?talk=room` and `/dev/lobby?talk=room` fill it; `talk=gif` adds a GIF and a key of no service; the scenes `react`, `say`, `call` and `burst` play the rest.

### Opening and end of a game

- **Opening hands**: while `view.stage` is `Mulligan`, `OpeningStatus` lists every seat's progress (`PlayerView.mulligan`). Off a phone (upright or on its side) the Mulligan decision floats in a centre panel at every table (`useOpeningOverlay`, `openingCardPx`): one row of 64 to 180 px cards, Keep and Mulligan, every seat's status.
  - The panel is sized from the table between top bar and hand dock (`openingPlace`) and clear of your pod (`OWN_POD_REACH_PX`); under `OPENING_ROOM_LEAST_PX` it stands over the opponents full width. Only the opponents dim (`opening-scrim`); the hand dock hides its copy (`useOpeningInOverlay`).
  - A phone keeps the hand in the dock and Keep and Mulligan in the bar (on its side in the controls dock), whose question is two lines (`shortMulliganText`).
- **Game over** (`game/GameOver`): a picture by ending (`endKind`), the sentence of `describeResult` (`fallWords`: "Bo fell to Cy's attack for 24"; of a long game the last falls and the viewer's own; pods, log and replay say the same), and each seat led by its commander's art (`SeatFace`); a team result names its members. A seat that leaves a running game concedes. A signed-in player sees the awards of the game above the ways on ([player-stats.md](player-stats.md)).
  - After a quick game against bots that this tab made, "Play again" (`PlayAgain`) starts the same deck, bots and strength at once, and the narrow button beside it opens the quick game dialog.
  - `ReviewBar` ("Look at the table and log") is a bar of its own at the bottom whose height the table gives up as `foot`, so it covers no seat; a Delves fight's end uses the same.
  - Who watched is told on the end screen when the table plays on, with a way there (`WatchNext`).
- **Play again** (`features/again`): after a game with others the end screen asks `GET /api/games/{id}/next` every 3 s while in view (`useNextTable`) and says over its buttons whom it is with or who waits there (`TableAgain`, `againText`).
  - Play again comes in ready (`readyOnArrival`: the lobby is shown and says who is missing), Another deck comes in to choose first. The seat's token goes along in the new address.
  - The finished table (`ReviewBar`), the front page (`ContinueGames`) and the game's replay show the same press as one button (`AgainLink`), from `magic.lastTable` in the tab's session storage, for two hours. Nobody is brought to a table without a press.
  - A watcher and a tournament match have none.

### Card faces

The rules of a state's sign are in [ui-design.md](ui-design.md), States of a card and Marks that can be seen.

- Text face (Text only, or while a picture loads): state, counters, loyalty and defense as marks (`statusChips`, `counterChips`, `statCounterOf`), keywords as text (`keywordLine`). `faceRoom.ts` holds the measures of a card (a row of marks is 18 px, `flowOf` lays marks into rows) and `faceMarks.ts` what the face draws, so each mark stands whole.
  - The face gives way first (`faceRoom`): the second lines of the type and the keywords, the type, the cost (never of a card still to be paid), the keywords, and the name's second line only where the marks would not stand in their fewest rows. Then words turn into signs with the same words in a tooltip (`narrowMarks.tsx`; a word wider than the row at once), then counters are folded.
  - Marks stand in one order: state, what it is doing, counters, what it is attached to and carries, what the table wrote on it, and last who checked its rules, which has its word only in free room.
  - Under `NARROW_PX` (76) a face is its name and signs, the name on a second line where the marks leave the room, so names that begin alike are told apart, and "Token" there under a token's name of one line. The count of a pile is 14 px bold from a card of 56 px (`StackCount`). A low card on its side draws its states beside its number (`TurnedMarks`) where it has no row.
- Picture face: `CardFace` draws state as layers off the art (`CardOverlay.tsx`): a foot stack of whole rows (`footRows`: damage, counters, grant marks, attached-to marks) and a head stack (by-hand mark, sickness, combat role, the prompt's note, identity marks); power and toughness where they differ from print (`statBadge`, `printed.ts`). Under `MARKS_MIN_PX` a face draws no marks.
- Marks never lie on each other: the number of the lowest tapped face takes its width from the row of marks, where "Tapped" comes last (`lowMarks`); a card under 60 px writes the fewest words (`Doing.least`: "Truce", "Back") before it falls back to a sign (`doingWords`); a covered card shows a whole line of its name, which ends before the marks on it (`headMarks.css`, `TUCK_MIN_PX`).
- A phased-out permanent stays the last of its row as a ghost (`splitBattlefield` reads `phased_out` after the battlefield): a mist over a text face, a grey picture (`data-phased-out`), and "Phased out" as its first mark.
- A card's spoken name (`cardLabel`) opens with the words drawn on the face at its size, in their order (`SeenFace`), then the rest: speech control finds a card by what it shows.
- News (`play/sinceTurn.ts`, `useNews`): as a turn of the seat ends the session keeps whose each permanent is and how big (`PlayState.since`). In the seat's next turn, until its first play (a land, a spell, an ability, an attack), a permanent that came wears "New", one with more power, toughness or loyalty "Grew" and one that changed hands "Taken", the last mark of its states in the quiet tone, the word itself at every width.
  - "New" stands in the place of "Sick" where its controller has no turn, a pile says how many ("3 new"), and a land that is nothing else has none.
  - The "+N" of a board that scrolls says "· new" while one lies below its edge (`useLitBelow`, `CAME`), and the tile of an opponent whose board is not shown says how many came ("6 new", `useNewCount`).
  - A page that comes back in the turn reads what came from the snapshot's log.
- What a card is doing (`doing.ts`, `useLinks`, `DoingMarks.tsx`): `doingOf` reads what resolved abilities left on a card, one `Doing` per kind in the order of `DOING_KINDS`: what it may not do (`modifiers`, goad, lost abilities), what a waiting trigger does to it (`StateView.lasting`), whose card it is, who may play it from exile (`playable`), the cards it holds (`exiled_with`), the chosen value (`chosen`; a secret one says "Secret"), what a copy was printed as (`copy.printed`, "Was Clone") and granted keywords.
  - A face wears the first two and "+N" (`fitDoings`); `doingWords` writes whole words in one or two lines, drops the sign before a word, and leaves the sign alone where no word fits. The same sentences are in the card's spoken name and first under the preview's picture (`PreviewDoing`), which narrows for them (`pictureOver`). What the grant marks say too is said once (`toldOnce`).
  - Permanents with different marks never share a pile (`doingKey`).
- Counters are words with their number on every card (`counterMarks.ts`), written shorter before one is left out ("+1/+1 ×3", "+1×3"; "charge×2", "char.×2"), stun, shield and finality first (`foldCounters`); the kinds without room are "3 more" with their names in the tooltip, never a plus and a number.
- Reveal and Note (`revealed.ts`, `HandMarks.tsx`, `RevealedChip.tsx`): `revealed_hand` and `revealed_top` are an eye chip; a revealed card carries "Revealed", `ObjectView.note` a `card-hand-note` mark.

### Preview and reading

- Preview: hover and focus show a card large. A click that only looks pins it, as do any card held for `HOLD_MS` by finger, pen or mouse (`lib/cardHold.ts`), a right click and R. While a question other than priority waits only a finger's or a key's look pins, so a mouse that missed presses on.
  - A press that acts on a battlefield card (chooses, taps, attacks) closes its large picture, so the other boards stay in sight for what comes next. The press that ends a hold plays, chooses, drags and pays nothing (`swallowEnd`, `lib/swallow.ts`). A phone says so once per browser after the tour, on the free part of its dock's first line, until a card is held (`HoldTip`).
  - The same rule holds for every card drawn from the view (`usePreviewHandlers`), the Delves cards (`useCustomPreview`) and the pictures of the builder and the deck lists (`HoverPicture`). A graveyard, exile or command chip opens a window whose cards follow it.
- Place: `previewFit` sizes it (under `PANEL_ALLOWED_FROM_PX`, 1280, at most `PANEL_SHARE` of the width) and `fitClear` (`previewClear.ts`) places it clear of the ranked `data-keep-clear` marks (`keepClear.ts`: answers, the hand dock, text, soft) and board cards, measured again as marks come and go (`useKeepClear`).
  - An open hover preview keeps its place while it shows that card, unless a further mark comes under it: it never jumps over the table as a question closes.
  - A pinned panel is placed once (`previewPlace.ts`) and lies over the boards, which stand still. For a card in a window of cards (`choice-overlay`, the opening hand, a dialog) it stays as narrow as the hovered one, so the other cards stay in sight. It never scrolls sideways (`PreviewWrap.test.tsx`).
- Reading (`useReading.ts`): while a card is pinned, a press outside the panel closes it and does nothing else (`swallowPress`); Escape, Enter and R close it; the arrows, Space, the page keys, Home and End scroll it; M opens its commands; no other key reaches the table. The question under it, its choices and its clock stay as they are, and nothing is sent.
  - The panel holds the focus; a player on the keyboard gets it back at the card, a mouse does not, since Space would play the card.
  - While a card is hovered, the wheel over it scrolls the panel's text, unless a list around the card scrolls. A hovered panel with more below says how to read it all until `READS_KNOWN` (3) cards were read in this browser.
- Content (`CardPreview`, `PreviewParts.tsx`, `inspect.ts`, `RulesText`, `rulesText.ts`): the picture alone in its column, each fact said once. The picture always asks the `normal` size.
  - Layout: hovered, the text under the picture; pinned on a wide window, the text in a scrolling column beside it (`roomyFit`, `INFO_COLUMN_PX`, `INFO_SHARE`).
  - The reason a card cannot be used stands in the head, and where the text is under the picture, before it, so a hover shows it without scrolling.
  - State (`stateFacts`): what the printed card does not show.
  - What a card holds or stands for (`holds.ts`, `useHolds.ts`, `PreviewHolds.tsx`): one tile for each other card, with its picture, what ties it to the card and what it gives or what becomes of it. Hovered, up to `MOST_PICTURES` stand as a row under the picture and more as lines, whose room comes off the picture's height (`holdsRoom`); pinned, all are tiles and a press shows one large. A merged permanent then has the text of the cards under the top one. What the tiles say, "Right now" and "Modified by" leave out while the card is hovered (`isTold`).
  - `nextStep.ts` says what a Saga, a Class or a Case does next, first under the picture.
  - Rules (`rulesOf`): the oracle text line by line; an ability offered now is marked "Can activate now" on its line, a clause played by hand with the by-hand edge.
  - Keywords (`keywordNotes`): each keyword once with its reminder.
  - "Modified by" lists `ObjectView.modifiers` (`PreviewModifiers.tsx`), the players it names and whose turn a duration means in the viewer's words (`durationWords`), a line pointing at its source on the table (`useSourceLit`).

### Card images

- `features/cards/images.ts` (pure): `cardImageUrl(source, face, size)` builds the server's picture URL ([server.md](server.md), Pictures) from a printing id, else the oracle id, or a token's description.
- `CardImage` is a lazy `<img>` in the card's 5:7 box over a skeleton; an error keeps the skeleton and retries after 5 minutes (a token's holds for the session, `missKey`); a missing printing falls back to the card (`cardImageFallbackUrl`).
- Prefetch (`prefetch.ts`, `useDeckPrefetch.ts`): the pictures of `DeckPictures` load ahead at idle moments, two at a time, in every size the table drew (`noteDrawnSize`). At a table none loads before it drew its first picture (`sizesAhead`), so they compete with nothing it waits for; none with "Text only", Save-Data or 2G.
- The server lists a seat's own deck whole but of another seat only what the table shows ([protocol.md](protocol.md), Visibility), so another full list loads only where it is public (an unchanged precon, "Open decks").
- Outside the table a card picture shows large on hover (`HoverPicture`, `hoverPreview.ts`, `hoverFit`); a deck preview card opens large on a click (`CardZoom`).
- "Card images" (On or Text only, `imageSetting.ts`) is kept in `localStorage`.

### Lists, chips and symbols

- Lists of cards (`ZoneDialog`, `LibraryTopChip`, `RevealedChip`): a list closes once a card pressed in it is played (`useClosesOnPlay`), so the payment and the targets are not covered; it stays open while the viewer only looks. The exile list stands in groups with a heading (`exileGroups.ts`): who may play the cards, then the permanent that holds them, then the rest.
- Deck lists (`DeckListDialog.tsx`, `deckLists.ts`, `PlayState.deckLists`): a library chip and the menu's Decks open the decklist the viewer may see (its own, a public one, its commander's tokens).
- Top of your library (`LibraryTopChip.tsx`): your first `known_top` card is a chip and stands at the head of the hand dock marked "Top", playable like a hand card.
- Companion (`companion.ts`, `CompanionChip.tsx`, `prompt/BringCompanion.tsx`): a pod chip; the Priority prompt offers "Bring <name> to hand ({3})" while `PriorityOptions.companion` is set.
- Player counters and effects (`playerCounters.ts`, `PlayerCounterChips.tsx`, `playerEffects.ts`, `PlayerEffectChips.tsx`): a chip per counter kind and per emblem or rule on the player (`PlayerView.effects`), what hinders first, with its source and how long it lasts (`PlayerView.sources`). The words of a mark on a player open on hover, on a press and by key (`WordsMark.tsx`); inside a tile, itself a button, the tile's name says them.
- Symbols in sentences (`SymbolText.tsx`, `symbolPieces`): wherever a sentence stands, a line with braces (`{5}{U}`, `{X}`, `{T}`) draws each as `ManaMark` or `TapMark`, sized in em, the printed symbol kept `sr-only`. `RulesText` draws the same marks.

### Manual menu

- The default way to act by hand is the Commands panel ([ui-design.md](ui-design.md#manual-commands-panel), `features/table/manual/panel/`); the card menu is the shortcut for one card.
- The panel opens with "To do by hand" (`DueGroup.tsx`) while the seat has due lines (`PlayState.dueLines`); a pass or Done clears them. The response clock stands sticky at its top (`PanelClock`).
- Pure helpers stand in `panel/` (`roll.ts`, `arrange.ts`, `tutor.ts`, `customToken.ts`, `lifeRun.ts`). Mana in Make starts on the commander's first colour (`startMana`).
- Every `Card` opens its manual menu on a right click, `m`, the Menu key, Shift+F10 or the Commands button of its pinned preview (`useManualMenu`, `menuStore`, `ManualMenuHost`); a right click also pins the card, the menu stands beside the panel (`besidePanel`), and both close together; a watcher has none. A card with a printed identity ends with Report ("Mark as broken", `fixMark.ts`).
- `offers.ts` (pure): `manualMenu` lists the entries, each an action or a form (`Ask`); `buildAction` holds forms to the protocol's limits. Any seat's card in sight has the menu; `hiddenCard` (`hidden.ts`) marks what the seat may not see, which offers a note only. Show, Sacrifice and summoning sickness stay with the seat's own cards.
- A choice sends `ClientMessage::Manual` and answers no decision; the menu shows "Sending: …" until the server answers. `play/manualLedger.ts` matches the server's batch or `Error` to the action; `useManualSender` keeps a row's newest line.
- The panel's Card group (`panel/CardGroup.tsx`, `pick.ts`) acts on the picked card (`PickBanner`, a dashed `data-picked` outline) with the rows of `manualMenu` (`commandsFor`).
- A card with `ObjectView.manual` (Partial or Manual) shows its clauses wherever it is read, so a player is never surprised that a rule is not enforced:
  - The face carries the by-hand mark (`ByHandMark`, `support-manual`); a press or `h` on the focused card opens the list (`manual/ByHandPanel.tsx`) without pinning the preview. A picture carries it at the head corner and a text face in its bottom left corner (`spot="foot"`), so the middle of a card is the card's to press.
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
- Use: `battlefieldStacks` (`rowStacks.ts`) groups a seat's rows once per view, both ways; `layoutSeat` fits the measured content box (`useContentBox`) with `fitLanes`; `Battlefield` writes `--card-w`, `--card-h` and each lane's width. A face is whole from 76 px. `fitPerf.test.ts` holds the cost for 6 and 12 seats.
- `fitLanes(box, counts, facing, limits)` (`laneFit.ts`, pure): lanes are lands, creatures and other permanents (`rowOf`), stacked in bands of shape `one`, `two` or `three` from the middle of the table outwards. Creatures take the card width, the others 0.8 of it (`scaleOf`); a band may fan its lands (`fanLane`) where that is lower. A binary search over `LANE_LIMITS` (224 px to 44) finds each shape's largest card; the largest wins, ties to `two`, then `one`. Without a fit at the floor the lowest shape scrolls, creatures first.

## Holding still

The table moves only when a change needs a new layout, and then in one step.

- Card size (`holdFit.ts`, pure): a board steps between the rungs of `CARD_RUNGS` (224 px down to 44, each about 8 % under the last). `fitHeld` keeps the width and shape the board drew last (`FitHold`, kept by `Battlefield`) while they fit.
  - It steps down to the largest rung that fits as soon as they do not, and up only when a fresh fit is `GROW_SHARE` (15 %) larger and that larger rung still holds one permanent more in every lane, so one permanent more or less never flips a size back and forth.
  - For `RESIZE_SETTLE_MS` after a window resize a room that moves is fitted from nothing; a question then finds the cards at their size.
- Bands (`holdBands`, `heldBands`): while the card width and shape hold, each band keeps the most height it was drawn at (`BandHold`, a band that emptied keeping its room in its place), so a line that empties or a pile that shortens moves no lane beyond it, an opponent's lanes above the middle of the table included. A size step, a new shape, a scrolling board or held heights over the box start afresh (`bandHold.test.ts`).
- The lane of other permanents stands at the band's right and runs from its own right edge (`CardRow` `fromRight`, the arrow keys mirrored), so a new artifact joins at its left and the cards already there stay in place (`otherLane.test.tsx`).
- Rows of the split: `holdSplit` keeps the rows `useBoardSplit` drew while the room is the same and both rows still fit their boards at the floor, unless a fresh split gives a board a card `GROW_SHARE` larger even with one permanent more in every lane.
  - Where neither has a fit, held rows stay while the fresh split lies within `SPLIT_DRIFT_SHARE` (8 %) of the room of them.
  - Rows split for another head of the opponents' area (before the pods were measured) are not held, and a head measured anew fits every board afresh (`noteResize`), so a table opens with the split and the card sizes a resize gives it and no room is left over the opponents' boards.
  - Boss mode does the same with its three rows (`holdBoss`).
- Pod lift (`podLift`, `POD_LIFT_VARS`): your pod column takes the strip's row and the gap above your board, or the strip under your board while a choice overlay is open, so the pod's box is the same in both. `TableGrid` writes the lift as custom properties and `SeatArea` `liftPod` (off a boss fight and a phone) takes them as negative margins. The strip's section lets presses through outside its sheet; the opening scrim is cut around the corner and a foot scrim dims it under a choice overlay.
- Pods hold still ([Pods](#pods)): a pod column draws no scrollbar and its lands chip reads the same open or folded, so mana, taps, clocks, chips and the board's card size change no pod box (`e2e/pod-stable.spec.ts`).
- Decision homes hold still: the strip, the dock, the phone's bar and the side column keep their boxes in every prompt, so no board moves (`sheetClear.test.ts`: every layout from a duel to the boss with six heroes and the phone; `e2e/decision-home.spec.ts` measures it). Only a phone's payment sheet and a window lie over the table.
- Slides (`useFlip.ts`): a card a redraw puts elsewhere (a neighbour left, a lane wrapped, a size step) slides in `FLIP_MS` (220 ms) on the Web Animations API from where it stood inside the list just before the redraw. A move of the whole list or a table that settled after the last draw slides nothing, and a pressed card never runs from under the pointer. Nothing waits for it, and under reduced motion it stands at once.
- Measure: `/dev/table?script=layout` steps through thirty states of `dev/layoutScript.ts` (`window.__tableScript.go(i)`); `node scripts/layout-jumps.mjs --base <dev server>` counts, per table and window size, the boxes of the hand dock, the strip, the board rows, each board and the first card of each lane that move more than 4 px from one state to the next (the sheet apart). `layoutJumps.test.ts` holds the split and the card sizes of the script under a budget.

## Prompts

`features/table/prompt/` answers the decision this seat faces; the rules are in [ui-design.md](ui-design.md) (Decisions, Flows of several steps), what each kind of play asks in [ui-abilities.md](ui-abilities.md).

- `PromptHost` renders `PROMPTS[kind]` keyed by decision id. `registry.ts` has an entry per `DecisionKind` (`kinds/<Kind>.tsx`); a new kind does not compile without one, and `kinds.test.tsx` fails on an `UnsupportedPrompt` stand-in.
- What loads when: the table chunk holds what a first table shows (Mulligan, Priority, PayMana and ChooseTargets among the prompts). The other prompts, the preview, the log, the chat and the rest of `laterParts.ts` load right behind it (`later.ts`), so a question never waits for code of its own. The rare kinds (`prompt/rarePrompts.ts`) and the bodies few games open (`lazyPart.tsx`) load apart, once the table is idle.
  - The frame of a payment or a choice of targets in the Stack tab (`StackPanel`) is the table's own, and a batch that comes before the words of its cue has none; `beforeLater.test.tsx` holds both.
- `usePrompt()` gives `{ id, name, decision, asking, answer, selection }`; `answer(a)` sends once per decision. `PromptLayout` draws the shared shape (name, lead chip, one polite sentence, `meter`, `choices`, answers) and portals its parts into the home (`useDecisionHome`): the answers stand right to left in the dock (`prompt-answers`), primary at the right end, and as the fixed foot of the panel block; Tab reaches the primary first.
- Decision homes (`prompt/home.ts`, pure): `decisionHome(kind, side, plan)` gives `panel`, `dock` or `bar`; `askedByCard(kind)` is false for the game's own questions (`ASKED_BY_GAME`); `detailPlace(kind, home, count)` gives `inline`, `list`, `window` or `sheet`.
  - Exactly one of `decision-panel` (in `StackPanel`), `decision-dock` (in `ControlsDock`) and `decision-bar` is drawn, each with `data-decision-id`, `data-decision` and `data-home`. While the panel is the home the dock draws `answer-jump`, or the answers themselves for a payment (`answersInDock`, `dock-answers`).
  - Off a phone the way, costs, modes and number of an announcement stand in a box at their card while the table draws it (`cardBox.ts`, `CardBox`, `data-home="card"`), and the panel keeps the asking card. `useBoxAt` places it, and the ability menu, off the card and the pass buttons, and off all the room a hand card takes as it rises (`restingRect`), so it stands still from its first frame.
- Decision detail (`prompt/detail/`): in a side column the Stack tab comes forward (`SideProvider`) and returns `DETAIL_HOLD_MS` (700) after the last answer. Where the dock is the home a list stands in `DecisionWindow`; `DecisionSheet` is a phone's payment sheet.
  - `StackPanel` draws `DecisionDetail`: a kicker, the asking card, a run of triggers (`runMemory.ts`), the choices and the rest of the stack (`StackRest`). The asked clause is marked (`asked-clause`) from `AskingView.text` and `clause`, else by `mayClause` on the Oracle text (the "you may" the question names outside reminder text, or the card's only one); a question not in the card's words (`AskingView.foreign`) marks nothing (`shownWords`).
  - `asking.ts` holds the rules, `useAsker` joins `asking` with the view; a departed source keeps its name and last picture, also while its trigger is not on the stack yet (`AskingView.identity`, `shownAsker`, `unheld`).
- Names in a question (`prompt/seatWords.ts`): the engine calls a player "seat 2"; `PromptHost` puts the table's name there in the question, its answers and its options, once for every prompt.
- The words of a button (`cardsText.ts` `noneLabel`, `numberChoice.ts` `numberWords`): with nothing chosen it says what that means in the verb of the question ("Sacrifice none", "Find nothing"; targets and modes "Choose none"), and a number says what it sets ("X = 3", "Not at all").
- Asked quote (`detail/AskedQuote.tsx`): where the dock is the home the asked clause stands quoted under the question (`asked-quote`); a phone's bar quotes it whole in the free room under the question (`asked-quote-bar`: three lines, four without answers below) and a press opens the card's words. A question that already says the clause has none (`saysAll`).
- Asking marks (`detail/AskMarks.tsx`, `boardBadges.ts`): the asking card, its cause ("just entered") and the card a chip or row points at (`lightCard`) are lit by style rules by object id, so no card redraws.
- **Forecast** (`fx/forecast.ts`, `ForecastBadge`, `forecastWords.ts`; [ui-design.md](ui-design.md), Forecast): the top stack item's `ObjectView.forecast` is a badge on each object and pod it names and a line in the panel; a hovered legal target asks `Preview` and says the reply in its tip.
- Counted amounts (`countedLine`, `countedWords` in `eventText.ts`): a stack item's `ObjectView.amounts` is a "Now: X is 3" line; a `StepDone` with `amounts` is a log line.
- Stack hover (`stackHover.ts`): hover or focus on a panel item, a strip chip or the asking chip ([ui-design.md](ui-design.md), Hover and focus) draws its arrows (`useStackArrows`) and lights its source and targets (`stackLights`).
- Card marks (`prompt/marks.ts`, `useCardMarks`): `markCards` gives `legal`, `dimmed` and `selected` (`HIGHLIGHT`; looks in [ui-design.md](ui-design.md), The board). Prompt cards carry `data-candidate`, never `data-object-id`.
  - A decision brings its marks in the store update that brings it and an answer takes them in its own (`prompt/opening.ts`: `OPENINGS` has the marks of every kind that marks cards); a prompt that leaves clears only the marks and notes it wrote.
  - A press before the prompt's code is in shows on the card at once and reaches the prompt as it comes.
- Keys: letters and digits are hotkeys outside fields and menus (`usePromptKeys`, `KeyHint`); focus starts on the answer the clock would give (`useDefaultFocus`).
- Cancel (`UndoButton.tsx`, `undo.ts`): every announcement step with `can_cancel` shows "Cancel the spell" or "Cancel the ability" (Escape); it sends `Undo`, which also untaps the mana tapped just before ([protocol.md](protocol.md), Decisions).
- Hand abilities (`prompt/activations.ts`): `abilityPlays` turns the lists of `PriorityOptions` into plays; `AbilityChooser` asks which, each with its cost and effect (`castDetail`) and a number key. Room doors are marks (`useDoorFaces`).
- Card prompts (`CardChoices.tsx`, the one picture grid for card choices): in the Stack column three to a row with quick buttons and search; without a column, or past `FILTER_FROM` (12) cards, in the choice overlay. A player target shows their commander's art (`PlayerFace`); a card under 76 px draws its compact face.
- Choice overlay (`prompt/choiceOverlay.ts`, `wantsOverlay`): portaled into `choice-host` over both boards (`CHOICE_AREAS`), a plaque of at most 80 % of the room (`overlayLayout.ts`, which also sizes its cards), several controllers' cards in one block per seat (`groupByController`). Its foot holds the sentence and View table (V).
  - It holds the cards the table does not draw (`windowCards`, `home.ts`); on a phone, whose window covers the boards, all of them once one is not drawn; past `WINDOW_FROM` (12) all of them, unless `useAllInSight` (`drawnCards.ts`) finds every one on the boards without scrolling. A board that scrolls counts the lit cards below its edge (`useLitBelow`, `data-slot="lit-below"`).
- Pick on board (`prompt/pickOnBoard.ts`, `PickOnBoardButton.tsx`): the button (V) hides the overlay and lets the table choose; the home adds "Show choices" (V).
- Twins (`prompt/twins.ts`): cards of one name under one controller carry the same number in the window and on the table (`twinNumbers`, `twinStyle`); a label adds what tells them apart (`twinFacts`).
- Phone boards (`boardFloor.ts`): a phone's boards floor at `PHONE_FLOOR_PX` (64), below which they scroll and merge; the split keeps your pod line and a band of your cards first (`ownFirst`).
- Mulligan: the sentence reads `bottom_if_keep`, `bottom_if_mulligan` and `free_mulligans`; the client derives no count.
- Priority sentence (`priorityText.ts`): one short line as Arena words it, with the reason where one covers the whole hand ("Nothing to play: land played, too little mana.", `idleWords`), a special action of the hand named like any other ("Foretell a card, or go on.") ("Play a land or cast a spell, or go on.", "Responding to Bo's Giant Growth: …", with an empty stack in another's turn "Cy attacks you and Bo: …", "Before damage: …", "End of Cy's turn: …" (`momentLead`)); the narrow dock holds it whole on two lines from a window 840 px high, else leaves the spell answered to the strip (`prompt-lead`).
- Attack lines (`combat/plan.ts` `mine`): an attack by or at the viewer's side (teammates, the heroes in boss mode; `useCombatPlan`, `AttackLinesContext`) draws strong, others at 35 %.
- Nothing to do: the newest `NothingToDo` of the turn shows in the steps it speaks for until the viewer answers, beside a prompt as a short status line.
- A play taken back: the viewer's newest `AnnouncementRewound` shows "<card> could not be played. <detail>" (`prompt/rewound.ts`) until the next answer; other seats read only that a play was not finished.
- Steps of an announcement (`StepChips`, `stepText.ts`; [ui-design.md](ui-design.md), The line of steps): a chip for each of `AskingView.steps` over every question; a press answers `Back` with the step's `back`; a step without `back` is no button. A mode the question says again is "Choose another mode", or no chip without a way back. The last pick of an exact or full number answers while the announcement can be cancelled (`answersWhenFull`).
- Presses that carry over (`carryOver.ts`): a payment's Confirm takes no press, and no Enter reaches another answer, for 300 ms after the seat's last answer and until it has stood for 150 ms; then every press counts, and the pass buttons wait as long after a payment (`justPaid`). A box at a card ignores the second press of a double click. A card that comes under a mouse at rest shows its preview only once the mouse moves (`pointerRest.ts`).
- What cannot be chosen now (`OptionOptions.barred`, `CostsOptions.barred`, `ModeOptions.barred`) stands at its place among the others with why under it (`BarredLine`): no press, key or focus, and the list has it as its description for a screen reader. The number keys count what can be chosen. A barred target (`TargetOptions.barred`, `barredTargets.ts`) is dimmed on the table with what is missing at its foot and when pressed, and the sentence names it.
- A card with one play and something it cannot use now (a cast short of mana beside its cycling) opens the chooser with both (`blockedPlays`); a press on a card that can do nothing says why for each way (`barredLine`).
- One question for several (`asOne.ts`, by `asking.as_one`): `ManaMix` has a button for all mana of one colour and steppers for a mix; `EachCard` has a row per card with its answers, one button for the same answer to all, and a Confirm that says how many of each; `AlwaysAnswer` stands under it as under a plain yes or no.
  - With `as_one.then`, `YesNo` asks how much to pay beside Don't, `ChooseCards` says which card of a search goes where in the order of the presses (Swap turns them round), and an X that counts targets is asked as its targets: `play/jointly.ts` turns the decision into the targets as it arrives and the answer into the X and its targets as it leaves, and `PendingDecision.counts` keeps the options of X for the cost.
- One question of equal triggers (`SameAnswer.tsx`, `sameAnswer.ts`, by `asking.same`): "All N the same" and "One by one" stand over the answers. All is chosen first, for targets one by one is; the choice holds for the rest of the group.
- Equal cards (`equalCards.ts`): `CardChoices` draws cards a player cannot tell apart once with their count; a press takes the next, the minus button or `-` puts one back. A card that differs in anything one can see or that has exiled another card stands apart and says why.
- Cost targets (`costTarget.ts`, `CostTargetWarning.tsx`): a card that both pays a cost and is targeted is badged, and the answer warns with "Pay anyway" or "Choose another"; it never refuses.
- Generic prompt (`genericChoices.ts`, `GenericAnswers.tsx`): a kind without its own prompt says "This decision is not supported in the UI yet" and offers a button per answer (at most 12).

### Prompts by kind

**PayMana** (`payment.ts`, as `mana_cost.rs` reads it; `PayColumn.tsx`, `paySlots.ts`):

- It shows a circle per mana owed (`paySlots`), filled with what paid it, and the sources grouped by what they make (`groupByMade`): those that pay first, then those that could help, in an order settled when it opens, one button per kind, Untap, and why a row is off.
- A source is offered only while the payment can still finish (`completable`, `candidates`); restricted mana follows `PayOptions.spend` (`spendRules.ts`); convoke, improvise, delve and life are rows (`PaymentSummary`).
- The home holds what is paid for ("Casting", or the ability's keyword, `PayOptions.ability`), the meter (`PayMeter`), Clear or Undo, "Pay for me" or "Pay the rest for me" (`fromPayment`, `completion`; the asked line `askedText`, `LAST_LIFE_ASKED`), Confirm while `covers` holds, and Cancel. `toPayment` sends `{ pool, restricted, taps, life }`.
- It opens with `PayOptions.proposal` laid out: the sources stand dashed with what they pay, and a press on another source takes it instead of one the player did not pick (`takenInstead`). The note under it names what the payment uses up, taps or takes from other work ("It taps Mutavault, which can do more than make mana.", `payText.ts`, `ManaOption.other_use`).
- A mana ability that does more than add mana (`PayOptions.announced`) is offered as Activate and sends `{ Activate: ref }`.

**Combat, targets and choices**:

- Mana shows what it is (`manaMade.ts`, `ManaStrip.tsx`, `sourceMarks.ts`, `paySwap.ts`): what a source gives comes from its `ManaOption`s or mana abilities, never words; the pool marks rider, restricted and kept mana and says "floating" where it stands among other figures; a group of restricted sources names what it pays for ("only for creature spells"); `ManaChoice` asks a mana ability's kind at priority. A permanent whose tap gives other than one mana wears its number (`tapMark`), any seat's alike: at its foot, beside the count of a pile, at the end of the name line of a covered card (`HeadMarks`). The payment says what stays in the pool (`leftOver`) and who changed the cost (`costReasons`, from `ObjectView.modifiers`).
- ChooseNumber (`numberChoice.ts`): up to twelve numbers of an announcement are a button each and a press answers (`NUMBER_BUTTONS`); any other choice has a field that starts on the smallest allowed number, skips `except` and draws the total; an open range stops at 99.
- DeclareAttackers (`kinds/DeclareAttackers.tsx`): a click toggles a creature; the main button counts what it sends ("Attack with all (3)"); with several defenders the last creature clicked goes to the next defender clicked (`combat/defender.ts`), and the held creature's line stands in the room of the sentence, so the dock keeps its height. A phone shows one board at a time, so its bar has a button for each defender (`attack-at`), the other homes a list. A `required` creature reads "Must attack". The main button is "Attack with all" while nothing is chosen and "Attack (n)" after; a doubled press on the first does not send the attack. In a phone's bar (`promptBand.css`) the tools stand on one line as icons and the answers share the last line, which keeps its place while the sentence changes. In a shared team turn each player declares their own creatures with the teammates' choices shown (`prompt/partyAttack.ts`).
- DeclareBlockers (`kinds/DeclareBlockers.tsx`): a click blocks the one possible attacker, else picks the blocker and then the attacker. "Must block"; a menace attacker reads "Needs 2+ blockers" and Confirm waits (`blockersNeeded`). A blocker that may block several stays chosen: each attacker clicked is added, clicked again released, and a click on the blocker ends it (`owedBlocks.ts` says which attackers it still owes).
- Piles in combat (`attackPiles.ts`): equal creatures a declaration treats alike stay one closed stack per place in it. `rowStacks.ts` splits a stack by them and keeps two places free for the parts, so a block wraps no row anew; a pile in combat stays lit (`data-in-combat`).
  - A press on a pile sends or calls back all of it; `AttackShare` counts the group at the defender chosen now with − and +, and Split shares it evenly. A pile of blockers or of attackers gives one creature at a time, and the sentence counts the attackers nobody blocks yet.
  - Attackers at one target that nobody blocks stay a pile through the combat. A creature with exert or enlist, one that must attack, and all of them beside banding stand alone.
- AssignDamage (`damageSplit.ts`): any whole split summing to `power`; the first split gives lethal (`DamageOptions.lethal`) in order; trample sends the rest to the attacked player (`damage-excess`); `unblocked` offers "Assign as though unblocked".
- ChooseTargets (`targetText.ts`): the sentence is `asking.question`, else the engine's `wording`. One target answers on the press (`answersOnPress`); on a phone the players then stand among the answers, opponents first, then allies, then the viewer (`opponentsFirst`). For several targets a phone's bar holds no list and no chosen card rests large over the board. With a `total` a target that would pass it is not taken (`fitsTotal`). With `keeps` the button that takes none says "Keep the target". A trigger has no Cancel; its way out is the clock's `Remove` ([server.md](server.md), Response clocks).
- Targets with shares (`shares.ts`, `ShareRow.tsx`), where `TargetOptions.divide` stands: one button gives what is left, first what destroys a creature (`restGiven`); the press that gives the last of it sends a cast's `Shares`, Confirm a trigger's.
- DivideAmount (`divideText.ts`) is the split of targets already chosen: a row per target, each at least `MIN_SHARE`, summing to `total`, starting even. With `aimed` it shares tokens alike that enter attacking among those they may attack: a row may hold none, one press gives a row all of them, and Split shares them evenly.
- ChooseCosts (`costsText.ts`): one optional cost is two lines that name the whole cost of the spell either way ("Without kicker {2}{U}{U}", "With kicker {7}{U}{U}", `CostsOptions.totals`), and a press answers; a gift is "No gift" and a line per opponent, by the seat's name (`costLabel`).
  - Several costs are a toggle each with "In all" for those taken; the button names the choice ("Cast without kicker", `confirmCosts`), sends the indices ascending and is focused, so a blind press pays nothing extra.
- The mana of a permanent with several kinds (`ManaChoice`) is asked beside the pass buttons; on a phone up to six kinds stand in their place, more in the window over the bar.
- OrderTriggers (`orderText.ts`): rows in resolution order, moved by ▲▼ or drag; equal triggers next to each other are one row with their count (`rowsOf`) until "Show each trigger". A done trigger of a run says by name what was chosen for it (`detail/runMemory.ts`). Under a coarse pointer the rows pressed take the first numbers and none moves. The answer is the list reversed.
- ChooseOption of more than 12 has a filter, and the types the viewer's own cards have stand first (`ownFirst.ts`), apart from the whole list.
- YesNo, ChooseOption and ChooseMode (`choiceText.ts`) ask `asking.question`, else the engine's `text`.
  - The answers of a YesNo are `asking.yes` and "Don't" (`yesNoLabels`; Yes and No without a verb), with `data-answer` "yes" and "no". With `asking.no` both say what they do, and where one is too long for a button the two are lines one under the other (`answer-lines`).
  - One of two piles (`asking.piles`, `PileChoice.tsx`) is taken by a press anywhere on the pile, which shows its cards.
  - A YesNo of a run shows its place (`RunDots`) and, under the answers (`standing` of `PromptLayout`; the stack sheet on a phone), "Always Yes"/"Always No".
  - ChooseMode with one choice answers at once, else Confirm waits for `min` where the last pick does not answer. "Total cost" stands under modes that cost for the set chosen now (`ModeOptions.totals`; the server gives it for up to five modes).
- The question where a commander goes says what sent it away, from the log (`downfall.ts`, `useDownfall`); the button names the place No leaves it in. Where the log does not hold the cause, the sentence says that place.
- ChooseCards (`cardsText.ts`, `PromptCard.tsx`): permanents the table draws are pressed there and not listed again, and one of them, or up to one, answers with the press.
  - From 13 cards, or 7 in a library search, `CardSearchField.tsx` narrows by name, type or text ("N of M"), and a digit in the empty box chooses the card of that number.
  - `one_per_name` and `groups` close cards of a chosen name or group. With a `total` (`cardsTotal.ts`) a card that would pass it is closed and the sum is worded; an `exact` total takes only a set that makes it.
- OrderCards and Scry (`kinds/OrderCards.tsx`, `lookText.ts`, `kinds/Scry.tsx`, `scryPiles.ts`): named trays (`Trays.tsx`, `trayWords.ts`). A press on a card sends it to the other tray, or first in an order; buttons, Alt and an arrow, or drag move it within one. Confirm says what it does; an untouched scry keeps every card on top.
- Loop (`loopText.ts`): a button each to repeat 10, 100 or 1,000 times and a field for another number; Stop (S); "Let it loop (draw)" for a loop that never ends; `folded` events move `seq` (`batchEnd`).
- R706ChooseDice, R509BlockPiles and P170aAssignSectors are rows of toggles with the clock's answer focused.

## Combat overlay and previews

`features/table/combat/` draws what combat will do from the engine's `combat_forecast` ([engine.md](engine.md), [protocol.md](protocol.md)); the client never works an outcome out.

- `useBlockPreview()` (`forecast.ts`) is the table's forecast while no choice is pending and the engine's preview of the choice being made otherwise (`previewFor`).
- `CombatOverlay` is an `aria-hidden` SVG over the table column: lines under the strip with a faint copy above. `plan.ts` (pure) draws attacker to player, planeswalker or battle, blocker to attacker (coloured by outcome), unsent choices dashed.
- Attack badges (`AttackBadges`, `attackGroups`): the defender's pod or tile carries a badge per attacking seat with the count ("⚔ 3"); an attacked seat wears `data-attacked` and a red inner edge (`ATTACKED_EDGE`). More than `BUNDLE_OVER` (5) attackers at one defender fold into one heavy line with a pill ("4 attackers → Cy", `geometry.ts`). `?prompt=attack-sides&teams=2v2` shows attacks at two opponents.
- `rects.ts` measures anchors when they appear and once per frame while something may move; a clipped card is replaced by its pod or tile, a tile scrolled out of its strip by an edge mark (`phone-arrows.spec.ts`). The strip shows the tile of the seat on the board, and while an attack stands the attacked one (`attackedSeat`), so an arrow ends on the player it means.
- Marks (`ForecastMarks`, `CreatureOutlook`): a sword and the damage dealt, "-N" taken and "Dies" (`data-doomed`), each a `role="img"` with words; a pod or tile a life chip (`LifeForecast`) and planeswalker chips (`WalkerForecast`); "≈" with `depends_on_choice`. The key (`CombatLegend`) lists only lines on screen.
- Total (`ForecastTotal`, `forecastTotal.ts`): under the combat declarations the dock or bar sums the forecast for the viewer's side, always drawn so the dock does not move (`combat-forecast.spec.ts`).
- The declarations publish their pending choice (`usePublishPending`, `pending.ts`; in a shared declaration the teammates' too, `PendingCombat.team`) and end with `PreviewOutcome.tsx` for a screen reader.
- Preview ([protocol.md](protocol.md), Preview): `session.preview(decision, answer)` keeps only the newest reply (`store.preview`); `usePreviewRequest` asks `DEBOUNCE_MS` (80) after the last change.

## Table feedback

`features/table/fx/` draws short animations for what a batch did. They decorate the true state, which the table already shows when they start: nothing waits for them, no answer is delayed, and ending one only removes an attribute.

- `watchBatches(store, fx)` (`batch.ts`) subscribes to the play store. `batchBetween(prev, next)` takes a change for a batch only when `seq` moved on by exactly the events appended to the log, so snapshots, decisions and chat never animate. `deriveEffects` (`derive.ts`, pure) returns `Effect[]` in a fixed order, each from the batch's events or the diff of the view; at most 24 deaths of a batch are drawn.
- A `died` effect carries the card's last look, so a ghost stands where it was (`GhostCard`, `aria-hidden`); a player who loses takes their permanents out without ghosts. A lane whose last permanent died keeps its place while the ghost plays (`useGhosts`).
- `createFx` (`store.ts`) keys effects by card, seat and row; one timer per kind and batch removes them after `FX_MS` (`model.ts`); a batch plays at most 120. `mode` (`off`, `reduced`, `full`) is read every batch; `reduced` plays still highlights only.
- `TableOptions.effects` is on except under vitest; a test turns it on with `renderTable({ options: { effects: true } })` and fake timers.
- `Card` sets `data-fx` and `data-fx-side`, `LifeFx` wraps the life figure. Durations are `--fx-<kind>-ms` in `fx/fx.css` (`fxCss.test.ts` holds them equal to `FX_MS`); `--fx-slow` stretches them.
- `fx.travel` (`travel.ts`, `places.ts`, `FxTravel.tsx`) flies the moves of `deriveMoves` with the Web Animations API on a fixed `aria-hidden` layer: sources are measured before React draws the batch, destinations on the next frame (`measurePlace`). `planFlights` staggers the legs and `keyframesOf` poses each one ([ui-design.md](ui-design.md), Feel). Nothing flies under `reduced` or `off`, and a new batch with moves ends the previous flights.
- `fx.strikes` (`strikes.ts`, `strikeLayer.ts`, `FxStrikes.tsx`, `full` only): combat damage dealt before anyone has priority is a strike, one per source and damage step; the source's picture winds up, lunges at what it damages and comes back in `STRIKE_MS` (1.1 s), holding the targets' `damaged` effects and ghosts until the hit (`splitImpacts`, `holdDeaths`).
- Moves to the stack and on, the spotlight, target arrows and the hand's reasons are designed in [ui-design.md](ui-design.md), Playing is legible. `stackTargets.ts` lists each stack item's targets with `gone` read from the view and log; `combat/stackArrows.ts` plans them as `target` lines in `CombatOverlay`'s `stack` layer, above the strip from 640 px, on a phone under the sheet with a faint copy above.
- A crowded stack (`stackGroups.ts`, pure): neighbouring items that are the same ability of one source and controller, or copies of one spell, fold into one chip with "×N". `chipsThatFit` keeps the top chip and what fits; the rest go behind one "+N more" button that opens the Stack tab. A stack anchor is `data-stack-chip`, else `data-stack-members`.
  - The count never depends on its own outcome: the room is measured as it is without the button, the chips keep room for the button with its widest count, a folded chip keeps its box, the strip keeps the same room for a stack that can fold (`data-can-fold`), and two counts that still measure each other settle on the smaller (`settledFit`).
  - The ghost of an item that left draws over the chip that followed it and takes no room (`placeGhosts`, `StackGhostChip`), so that chip keeps its place on show; over a chip narrower than its mark it keeps the mark's icon, and a chip in focus hides it (`fx.css`).
- Log wording that needs the surrounding events (`eventContext.ts`): the resolving spell ("X counters Y"), an activation's targets, and an ability's source, so a resolving ability reads "An ability of X begins to resolve".
- An ability the Ring gives (`granter.ts`) is named after the Ring in the log, stack, preview and trigger order ("The Ring's ability triggers (Nazgûl, Ana's Ring-bearer): …"), from the event's origin or `EventNames.granter`.
- Table moments (`moment/`): `watchMoments` shows public events to every seat: `Revealed` cards as compact tiles with who and why (`RevealTile`, the reveals of one ability of one player in one window (`withMoments`), with what became of each across its picture once it moves, `wentWords`; at most 150 px wide, 96 on a phone, in a list of at most 34 % of the window; none for the seat whose own hand is shown; the reason is found in the 200 entries before the batch where a question stood in between; all moments leave the side area free, and the controls of a phone on its side; the preview shows the card as revealed, `PreviewTarget.shown`), a die (`rollFaces`) and a coin turning in 3D (`CoinFace.tsx`). At most three stand for `momentMs`; Escape or Dismiss ends them, and so does the viewer's next answer once each has stood `LEAST_MS` (`playOn`) or press on a board with a mouse; on a touch screen a press beside them ends them at once: on a board it does nothing else, on an answer or the hand it acts too. A coin call is a `ChooseOption` drawn as Heads and Tails.

## Turn cues

`features/table/turn/` shows whose turn it is and what the game passed, from the batch that arrived. A cue only reads the play store: none waits for, delays or paces an answer, and each reads what every seat sees ([ui-design.md](ui-design.md), Turn and focus).

- `feed.ts`: `deriveFeed` (pure) gives `{ banner, lines, skipped, announcement }` for one batch (`feedBetween` for two play states). A step is skipped when it began and ended inside the batch with a round of priority passed and nothing in it that the table shows (damage, a spell, an ability). The lines are, as the viewer's turn begins, what the others did since their last one ("Earlier · Bo: cast Opt"), then the newest line the log does not draw quietly (else another player's "Bo didn't attack" or "block"), the skip note and "You had no plays" for the viewer's own main phase passed without a yield. `feedLeak.test.tsx` requires equal feeds for games that differ in one hidden card or in pace.
- `timing.ts` holds the times of [ui-design.md](ui-design.md) (Turn and focus); `bannerTimes(reduced, slow)` stretches them by the dev route's `?slow=`.
- `useTurnFeed(onFeed)` calls back for every batch while the table draws its timed cues (`TableOptions.cues`, on except under vitest).
- The turn badge and the banner take their words from one place (`whoseTurn`, `turnText.ts`), so a turn a team shares is "Your turn" or "Your party's turn" in both.
- `TurnBanner.tsx` is a band in the top bar's free room after the step ladder (`TopBar` draws it as its spacer, so nothing moves or is covered); `bannerPlace` hangs it under the bar where the room is under 112 px. It names the round; a polite live region (`turn-announcement`) says the same with the turn number. `TurnTicker.tsx` is one line in the strip's bottom row. Both are `aria-hidden`.
- Control of a player (CR 722): the turn badge adds "you control them", "Bo controls you" or "Bo controls them" while `TurnView.controlled_by` is set (`turnText.ts`), and the hand dock shows the controlled seat's hand to its controller (`handSeat`), who plays from it.
- `StepLadder.tsx`, `ladder.ts`: the step marks in runs of one phase (`phaseRuns`, `pipStates`: lit, passed, to come, skipped). They are the stop buttons; for a seat that cannot set stops the ladder is `aria-hidden` and the badge says the same in words.
- `phase.ts`, `usePhase.ts`, `PhaseTag.tsx`, `phase.css`: `phaseOf(step)` gives `{ id, name, icon }`; `TableGrid` writes `data-phase` on the table root and `phase.css` points the live tokens at that set on the parts that carry `data-phase-tokens` (the bar and the strip), so a phase styles no card; what takes the theme carries `data-themed`. `phaseTokens.test.ts` holds the contrast and colour-vision distances of [ui-design.md](ui-design.md) (Phase themes) with `test-utils/vision.ts`.
- A ticker line that does not fit says less in whole words (`turn/wholeWords.ts`): skipped steps name fewer and count the rest, then give their number, any other line without its last words.
- `cueTokens.test.ts` holds the contrast of the cue tokens, seat edges and priority dot in both themes.
- Tests drive a table with `renderCueTable` (`test-utils/cueTable.tsx`) and batches from `test-utils/turnEvents.ts`.

## Sounds

`features/sound/` plays short, quiet sounds at the table, synthesized with WebAudio, so no sound file ships.

- Cues (`cues.ts`, pure): `soundCueBetween(prev, next)` gives at most one cue per change of the play store, the strongest first: `won` when the result names the viewer, `turn` when the viewer's own turn begins, `decision` when a decision for the viewer arrives while none was pending. A first view, a spectator's table and any other seat's turn, decision or win give none.
- The table (`tableSounds.ts`, pure): `tableSoundsBetween` reads the batch of `batchBetween` (a snapshot, a decision or chat is none) and gives the sounds of its events, each kind once, the strongest first, at most three. A draw or a shuffle of another seat is its hidden event, so every seat hears the same and no sound tells a hidden card. `playTableSound` (`tableSynth.ts`) plays the voices of `TABLE_VOICES` (each under 400 ms) `SOUND_GAP_SECONDS` apart on the audio clock: no timer waits and no answer is delayed.
- Settings (`soundPrefs.ts`, every access in try/catch, followed by every tab): `mtg.sounds` (`off` mutes everything), `mtg.sounds.table` (`off` keeps the cues only) and `mtg.sounds.volume` (0 to 1, default 0.7). One choice sets both switches (`soundChoice.ts`), in the table menu and beside the theme in the header, for guests too.
- `useSoundCues` runs in `GameTable` while `TableOptions.sounds` is on (everywhere but under vitest and the replay viewer); a browser without WebAudio, or before the page was clicked, plays nothing and throws nothing.

## Pace controls

The Priority prompt's controls (`prompt/PassControls.tsx`, in the controls dock), over the wire rules of [protocol.md](protocol.md) (Pace of play) and the privacy rules of [ui-design.md](ui-design.md) (Priority, stops and information leaks).

### Primary button and yields

`data-slot="primary-action"` answers `Pass`. `primaryLabel` (`passWords.ts`) is display only; "Pass priority" is its `aria-description`. Resolve and End turn are never one button: in the last window of the viewer's turn over an empty stack (`lastWindow`) no primary button is drawn, so a Resolve pressed twice never ends the turn.

| Situation                                 | Label                                             |
| ----------------------------------------- | ------------------------------------------------- |
| a spell on the stack                      | "Resolve <top spell>" ("Resolve" in a short dock) |
| the viewer's turn, before the last window | "Next: <next step>"                               |
| the viewer's turn, End step, empty stack  | no primary button; "End turn" alone               |
| another seat's attackers or blockers      | "Next: <next step>"                               |
| another seat's turn, any other step       | "Continue"                                        |

`dockForm(regions)` (`layout.ts`) sets the words: `full` (from `DOCK_FULL_MIN_MAIN_PX`) with key hints, `short` with short words, `compact` on a phone.

- "End turn" (`secondary-action`, `endTurnShown`) asks `yieldUntil('EndOfTurn')`; on another seat's turn it reads "Pass turn" (`endTurnWords`). A phone's dock draws it on the seat's own turn and keeps it in the menu on another's. "More ways to pass" holds "Resolve all" and "Pass until my turn" (`MyTurnThrough`: opponents' spells do not stop it, a real choice does).
  "More ways to pass" also holds "Always yield to <ability>" over an ability every player can read.
- "Resolve all" (`resolve-all`, from `RESOLVE_ALL_FROM` (2) objects on the stack, out of Full Control) stands beside the primary button and asks `yieldUntil('Resolve')`; End turn then waits in the menu.
- A yield is asked once per prompt; under Full Control the server refuses yields, so neither End turn nor the menu is drawn.
- `YieldIndicator` shows while `yielding` is set (only `Welcome` and `Yielding` set it).
- Take-backs (`TakeBackControls.tsx`, `takeBackText.ts`; [protocol.md](protocol.md), Take-backs): the seat's offer is "Undo Shock", in the tooltip "Take back casting Shock"; a seat in `waiting` gets the request with seconds left, Allow and Decline (`voteTakeBack`); endings and refusals are a status line for `TAKE_BACK_NOTICE_MS` (6 s).
- Going back (`GoBackControl.tsx`, `goBackText.ts`; [protocol.md](protocol.md), Going back): the seat's offer is "Back to main phase", or "Back before blocks" for the step in which the attack already stands, in the dock's head (`go-back-slot`, Backspace); a request asks the seats in `waiting` to Allow or Decline (`voteGoBack`), the asker can Cancel (`cancelGoBack`). A request holds the room it needs in the head (`data-request`). The log reads "Ana went back to the precombat main phase". `/dev/table?goback=ask|wait`.
- Undoing mana (`prompt/manaUndo.ts`): at priority a source in `PriorityOptions.undo_mana` is legal and a press untaps it (`UndoMana`); one with a refusal says why ("That mana was spent").
- Stack stops (`stops/StackStopsMenu.tsx`, `play/stackStops.ts`): "Ask me on the stack at" every object, opponents' only, or only what targets me or mine (`AutoChoices.stack_stops`), saved with the account.
- Auto-skips (`table/autoSkips.ts`): "Auto-skip triggers" (`stops/AutoSkipToggle.tsx`, saved with the account) with its list of auto-passed abilities; "Pass until my turn" (`stops/PassTurnToggle.tsx`) sends `Yield { MyTurnThrough }` or `CancelYield` and lasts one game. A stack chip, the stack preview and a trigger's question offer "Always pass this trigger", "Always Yes", "Always No" or "Always use this order", each sending `AutoSkip` before the answer.

### Stops and Full Control

`features/table/stops/` and `play/session.ts`. The server decides the windows ([protocol.md](protocol.md), Stops and Full Control); the page asks and shows what the server holds.

- `stops` (`{side, step, keep}`) and `fullControl` (`Off`, `NextWindow`, `Held`) are replaced whole by `Welcome`, `Stops` and `FullControl`.
- Default stops (`play/flowPrefs.ts`, `DEFAULT_STOPS`): the own declare attackers and postcombat main, at a fresh table's first `Welcome` for a seat that saved none.
- By-hand window (`play/byHand.ts`): the server holds a seat after its own `manual_owed` spell or ability resolves, an ability is left to the table (`AbilityLeftToTable`) or a by-hand line comes due (`ByHandDue`); the Priority prompt reads "Apply <Card>'s text by hand, then continue."
- The step ladder is the stop ladder (`turn/StepLadder`, `StopMark`, `play/stops.ts`): each step that gives priority is a button (`data-slot="stop"`, `aria-pressed`, `data-keep`); untap and cleanup take none; one tab stop. A press sets a one-turn stop or clears one; Shift or Keep sets a lasting stop (`pressRequest`).
- `StopControlsProvider` holds the Keep toggle, the side ("Mine" or "Theirs", `StopSideSwitch`) and `press`. The ladder sits in the top bar from 1024 px (`TablePlan.ladderInBar`), else in the Stops panel.
- `StopsDock` is the dock's Stops button: its panel (`StopsBar`) holds the ladder where the bar has none, Full Control (`FullControlToggle`), the auto-pass switches and the stack stops; the button names what is held (`paceMarks`: "Stops, 2 set, passing until my turn").
- The Full Control menu (`FlowMenu.tsx`) ends with the pace settings: "End my turn by hand", the auto choices (`session.setAutoChoices`, saved with the account), the abilities always yielded to, each with a way to take it back, and the default stops. "Always pay for me" is answered on the server, so it never shows a prompt.

### Response clock

- A `Decision` with `deadline_ms` sets `pending.deadlineMs`; the session counts it down (`PlayState.clock`) and at zero clears `pending`.
- `prompt/ResponseClock` is a `role="timer"`; its last three seconds are urgent (`data-urgent`).
- Away seats (`play/awayClocks.ts`, `AwayMark`, `presenceText.ts`): `Presence` starts that seat's clock; the waiting line adds "Bo is away: the game acts for them in 12 s".
- Timer bank (`BankMark`, `bankText.ts`): the public `PlayerView.bank` in Arena's word ("2 timeouts left"); a spend reads "Timeout used, 1 left" for five seconds (`data-spent`).
- Turn time (`TurnTimeMark`, `lib/turnTime.ts`): each seat's time on its own turns as m:ss, ticking on one shared second (`useSecondTick`).

### Keys

| Key                             | Action                                                                                                                                                                 |
| ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Space                           | presses the primary button, also after a click on a card (`pointedCard`); on a card a question already chose it answers (`spaceAnswers`), where Enter lets the card go |
| Enter                           | presses "End turn"; where none is drawn the primary button (`enterYields`), a payment's Confirm, a chosen attack or block and a complete discard                       |
| Shift+Enter or another modifier | nothing                                                                                                                                                                |
| Ctrl alone                      | Full Control `NextWindow`; again, Off                                                                                                                                  |
| Ctrl and Shift                  | Full Control `Held`; again, Off                                                                                                                                        |
| Arrows                          | land on the first lit card, the hand's at priority (`useTableArrows`)                                                                                                  |
| A                               | moves the focus to the answer: a Confirm, else the first choice, in the bar or in its window, never Cancel (`answerStops`)                                             |
| 1 to 9, 0                       | the modes, options, cards or players of a question, as their buttons show; in a discard the number over a card of the hand (`handKeys.ts`), then Enter                 |
| K, M                            | Keep and Mulligan at an opening hand                                                                                                                                   |
| Backspace                       | "Back to <step>" while offered                                                                                                                                         |
| R                               | reads the card under the mouse or the focus; again, closes it                                                                                                          |
| M on a focused or read card     | its commands                                                                                                                                                           |

Space, Enter and the arrows act only when nothing has the keyboard (`isFocusFree`); `useFullControlKeys` follows the same rule and `ModifierChords` fires on release, so Ctrl+Shift+I and Ctrl-click do not count. A card's question in its home follows [ui-design.md](ui-design.md) (Keys) through `prompt/homeKeys.ts` (`useHomeKeys`).

## Replays

What a replay is made of, its moments, links, keys and "Play on" are in [replays.md](replays.md); this is how the page is built.

- `/replay/$gameId` (`features/replay/ReplayPage`) loads `GET /api/games/{id}/replay` and its head (`net/replays.ts`) and draws the real `GameTable` (`ReplayTable`) over a store it writes and a session that refuses every action (`replaySession`). `TableOptions.replay` makes the strip and badge say whose turn and step it is (`replayLine`) and drops the waiting marks; no sound and no tour run.
- `createReplayPages` (`replayPages.ts`) loads each seat's later pages in order behind it; the time line spans the whole replay, a step not loaded yet shows "Loading steps…".
- `outlineOf` (`outline.ts`) is what the time line draws: the head, or turns and lives read from the steps without one. `TimeLine`, `MomentStrip` and the highlights button stand in `FOOT_PX` (92) under the table (`TableOptions.foot`: the table lays itself out for the window less the foot), in the controls dock on a phone, where a phone on its side scrolls to the last rows. `momentWords.ts` holds the sentences.
- `usePlayback` holds the step and what plays (every step, the highlights, one moment); `highlights.ts` is its pure timetable. `place.ts` reads and writes the address; the route replaces it `PLACE_MS` after the last move. `keys.ts` holds the keys and the words of the help entry (`TableOptions.help`); `NextAction` is the preview's button (`TableOptions.CardAction`, `nextAction.ts`).
- `createCursor(steps)` (`replayModel.ts`, pure) gives the view and the log after any step, folding with `applyBatch` and `appendLog` from a frame kept every `CHECKPOINT_EVERY` (20) steps, so a step forward costs one fold and a jump back at most twenty.
- A toolbar in the place of the pass controls (`SpectatorControlsContext`) holds the steps, Play (a step every `PLAY_STEP_MS`, 900 ms), the speed and "Seen from": `withPerspective` turns the table to that seat as a spectator's view, loading that seat's own replay once (its hand face up) and keeping the step.
- "Play on from here" (`PlayOn`, `net/playOn.ts`), for who held a seat, opens a window that names the turn and asks who plays each other seat. At a step the offer does not hold the window says why and offers the last step it does.
- My games links the replay where `MyGame.replay` says there is one; the game-over screen shows the best moments in room kept from the start (`EndMoments`).

## Accounts and games pages

Sign-in uses the server's accounts ([server.md](server.md); bodies in [protocol.md](protocol.md)). A guest needs no account. A server without `DATABASE_URL` answers 503 `accounts_unavailable`, and the app then offers no sign-in.

- `net/accounts.ts` `createAccountsApi` sends `credentials: 'include'`; a failure is an `AccountError {code, status, retryAfter}`, and `AUTH_ERROR_CODES` is a `Record` over the generated union, so a new code needs words to build.
- `features/auth/store.ts` `createAuthStore` (`appAuth`, started by `AuthProvider`): `status` is `loading`, then `signed-in`, `signed-out` or `unavailable` (503); an answer older than the newest question is dropped.
- `/login` and `/register` (`AuthScreen`, `AuthForm`) check username and password with copies of the Rust rules (`rules.ts`), whose sentences stand only on the register form; the password lives in no React state. Every `AuthErrorCode` has a sentence and a field (`errors.ts`; a wrong sign-in names neither half). With registering closed (`GET /api/auth/options`, or 403 `registration_closed`) the page says so.
- `next`: `sanitizeNext` (`features/auth/next.ts`) accepts only a path on this site (no `//`, backslash, control character, fragment or `/login`), since a seat token must not travel in a query.
- `/precons` (`PreconsPage`, `net/precons.ts`; 503 `cards_unavailable`): an illegal precon adds a pill (`LegalityPill`) and Play stays enabled. `PreconDialog` shows each card and, when not Verified, its clauses as each reason's `quote` (`ClauseList`). Play opens the quick game with `deck: "precon:<code>"` for seat 1.
- `/games` (`MyGamesPage`, `GameRows`): each row names the player's deck (`MyGame.deck`) and how the game ended or its state while it has not (`Standing`); from 8 games a search over players, decks, state and result.
- `/accounts` (`AccountsPage`, admins): makes accounts, sets a new password (`generatePassword()`: 16 characters without look-alikes) and removes an account; `CredentialsPanel` shows the credentials once. A 403 `forbidden` drops `is_admin`.
- `/stats`, `/stats/<player>` and `/stats/<player>/vs/<player>` (`features/stats`): how each player of the circle plays, any two against each other and the records ([player-stats.md](player-stats.md)); `/dev/stats` shows them over the wire fixture.
- `/admin/games` (`GamesPage`): `LiveGames` lists `GET /api/admin/games`; "End game" asks for a reason of at most 200 characters.
- Feedback (`features/feedback`, `net/feedback.ts`, `net/adminFeedback.ts`; [feedback.md](feedback.md)): `openFeedback` (account menu, `TableFeedback` in the table menu) opens `FeedbackWindow`, drawn once by the shell (`FeedbackHost`) and loaded with the first opening. It is no modal: the page and a table's question stay live beside it, keys pressed in it stay in it, and Escape closes it. `/feedback` (`FeedbackPage`) is the admins' shelves; `StrangersWords` draws what a player wrote as plain text that breaks anywhere.
- `/settings` (`SettingsPage`): `ChangePasswordForm` keeps this session; `DeleteAccountSection` asks for the password and refuses for the admin (409 `admin_account`).
- `/support` (`CardSupportPage`, `net/cardSupport.ts`; [server.md](server.md), Card support): the share of Commander-legal cards that play automatically, the trend as stacked bands of four groups (`bands.ts`), the shares per popularity bucket and the feed (`feedLine`).
- `/decks` (`DecksPage`, `net/decks.ts`): a `DeckRow` shows the commanders' pictures, the name with the marker (`DeckMarker`, `checkNote`) and one line of commanders, format, count and age, so a screen holds many, and an illegal deck's pill.
  - Groups (`features/decks/groups`, `net/deckGroups.ts`): collapsible sections (`GroupedDecks`, folded state on the server) in the owner's order, Ungrouped last; a deck may be in several. A drag moves a deck to a group (Ctrl or Alt adds it).
  - Import shows the check of a list as soon as it is there (`ImportCheck`, `POST /api/decks/check`), in Freeform when it holds two to four of a card and no commander (`guessFormat`). A line with a name the server does not know gets a button for each near name, which corrects the line and reads the list again (`replaceCardName`).
- `/decks/$deckId` (`BuilderPage`, route `decks_.$deckId.tsx`): the search (`useCardSearch`) waits 250 ms and pages 40 hits; the deck is a draft of pure functions (`deckEdit.ts`, at most 250 cards); Save sends it whole; leaving unsaved asks (`useUnsavedGuard`).
  - Deck check (`report.ts`, pure, over `DeckReport`; [deck-check.md](deck-check.md)): a counts line, a `SupportMark` with plain reasons on every line that is not Verified, and legality apart. `CheckBar` adds "N cards to read"; `ToRead` (`lib/toRead.ts`) draws that count as a link wherever a deck is shown.
  - Live check (`useLiveCheck`): a draft that differs from the saved deck (`checkKey`) is posted to `POST /api/decks/check` after 600 ms at rest; until then the saved report shows "as saved".
  - The deck pane (`DeckPane`): pictures by type or a list (`LookToggle`), each line with "Play by hand" (`ByHandToggle`). `SaveBar` says whether all is saved or why it cannot save; legality never stops a save. Its Play saves first and opens the quick game. On a phone Save also stands beside the Search and Deck switch, so a card added from the search is saved there, and the search's filters fold behind "Filters", which counts those set.
  - Commander slot (`CommanderSlot`): a card enters the command zone only after the server's check accepts it (`judgeCommander`, `commanderCheck.ts`). The commanders' identity (`identity.ts`) feeds a colours filter.
  - Card preview: each clause the game cannot resolve (`CardDetail.reasons`, spans in Unicode scalar values) is underlined with a note number (`clauses.ts` `segmentsOf`).
- Art (`ArtPicker.tsx`, `artChoice.ts`, `net/printings.ts`; [server.md](server.md), Art): "Choose art" opens the card's printings newest first with a filter; a choice is saved at once (`PUT /api/decks/{id}/printing`, `setPrinting`); "Use this art in all my decks" stores the preferred art (`/api/me/printings`). The lobby draws `DeckPicture.printing_id`, the table `ObjectView.identity.printing_id`.
- Fix marks (`features/fixmarks`; [server.md](server.md), Fix marks): `FixMarkButton` ("Mark important to fix") on the builder, previews and the card menu for cards that are not Verified, with a note of at most 280 characters; a refusal reverts with the reason (`describeMarkError`).
- Not-validated list (`features/decks/unvalidated`): `/decks/unvalidated` and `/decks/$deckId/unvalidated`; `useUnvalidated` checks each deck, `model.ts` merges or groups the cards (`mergeDecks`, `groupByDeck`); each card shows its clauses (`DiffersList`, `ClauseList`) and "Play by hand in <deck>" (`PlayByHand`).
- Tournaments (`features/tournaments`, `net/tournaments.ts`; [server.md](server.md), Tournaments): for signed-in players (`SignedInOnly`). `/tournaments` lists and creates; `/tournaments/join/$code` signs up alone or into a 2v2 team; `/tournaments/$tournamentId` (`TournamentPage`) shows the round, the organiser's one next step (Start, Pair next round, Finish), standings, rounds with result pickers and "Play your game", and entrants; it reloads every 15 s while running.

## Delves

The run pages and the boss table of [delves.md](delves.md); what the pages show is there (Interface).

- `/delves` (`DelvesPage.tsx`) has the player's runs, the new-run form and the rules in short (`DelvesRules.tsx`). `/delves/join/$code` (`JoinDelvePage.tsx`, `joinLink.ts`) is the link the party lobby copies: one press joins the party.
- `/delves/$delveId` (`DelvePage.tsx`) follows one run over its socket (`followDelve` in `net/delves.ts`): frames show at once, a lost socket reads the run once over REST and reconnects with the game socket's backoff. Each stage says its next step (`nextStep`).
- Theme: the root's `data-delve-theme` (`floorTheme`) swaps the `delve`, `delve-stone` and `relic` tokens for the floor's set.
- `PartyLobby.tsx` picks decks with `DeckPicker.tsx`, whose collapsible sections are shared with the lobby's chooser (`folds.ts`); nothing is sent before Take.
- The descent (`BossLadder.tsx`), the camp vote (`VotePanel.tsx`, changeable until all voted) and the party vote on a risky relic or an event's choice (`BallotPanel.tsx`, `partyVote.ts`), with Abstain and a clock (`DelveView.ballot_seconds`).
- Scenes (`DelveOffer.tsx`): card picks and shop cards as pictures (`NamedCard.tsx`); relics as `CustomCardFrame` cards edged by rarity (`RarityTag.tsx`, `rarity.ts`); an event as a story card with Cost and Reward chips (`EventScene.tsx`, `eventEffects.ts`), a choice the hero cannot take shut with its reason (`blockedReason`, `heroFacts`).
- Satchel and upgrades: `upgrades.ts`, `HeroGear`, `MirrorPool` (`DelveView.mirror`); a card or relic loss cannot be skipped. Results: `ResultPanel.tsx` (`Run.results`), also in the chronicle.
- Leaderboard (`DelvesLeaderboard.tsx`; [delves.md](delves.md), Leaderboard): a tab per Heat. From the `aside` breakpoint it stands in the right gutter in a 16rem column, below that after the content (`delves-leaderboard.spec.ts`).
- A fight (`BossIntro.tsx`) opens the game; in the game page `FightLobby.tsx` (`GameInfo.delve`) replaces the lobby, and the page returns to the run when the fight ends.
- Motion is `motion-safe`; `/dev/delve?state=<state>` shows each state on a fixture, `state=list` the page of runs (`dev/devDelve.ts`).
- At the table: a Spirit and a boss phase are seat chips (`campaignFacts`), phase emblems and relics emblem chips. A boss seat carries a crown and the `boss` edge, a fallen hero the Spirit look (`table/campaign/`, `campaign.css`).
- **Boss mode** (`BossLayout.tsx`, `layout.ts` `BossSides`, `selectors.ts` `bossSidesOf`): the boss's side on top (its board wide with its pod, minions in columns), the party at the bottom (the other heroes as tiles over their boards, your board below).
  - The three rows share the height (`bossSplit.ts` `splitBoss`, `bossRows.ts`, `Regions.party`): your card is the largest rung at which the rows fit with the boss's card at its fair share of yours (`BOSS_FAIR_SHARE`, 0.66) and the allies' at `ALLY_SHARE` (0.6), the boss then growing to `BOSS_SCALE` (0.85) of yours within `BOSS_SIDE_MOST`. A held split that starves the boss gives way (`holdBoss`).
  - The boss's side splits by permanents (`sideShares`, `sideFit`, `leadCard`, `minionCard`); a minion over narrow lanes keeps a two-line pod (`minionOneRow`). The allies share their band by permanents (`allyShares`), a tile strip under `ALLY_ROW_MIN_PX`.
  - The boss's board keeps room for a few permanents from the start (`BOSS_READY_COUNTS`); an empty board elsewhere is one line (`ALLY_LINE_PX`, `OWN_LINE_PX`); an idle hand dock is a slim bar (`HAND_SLIM_PX`, `handSlim`). The opening decision floats in the centre as at every table.
  - A phone shows tile strips over one board; under `SHORT_PHONE_PX` (760) the bars keep to one line (`TILE_LINE_PX`, `SeatPanel` `fold`, `bossGapPx`).
- Boss abilities (`campaign/bossAbilities.ts`, `BossAbilities.tsx`): one row of chips over the boss's side from `BossView`, the rest counted on "All". The modifier leads and says its first sentence, the others their names (icons alone beside a written rule on a phone). The phases are a pill after the turn badge (`PhaseCountdown.tsx` `BossPhasePill`) whose words fit its width.
- Custom cards (`campaign/customCards.ts`, `CustomPreview.tsx`): an ability chip, the phase pill or an emblem of the campaign content opens the card preview as a framed card (`PreviewTarget.custom`, `customPreviewId`).
- Spirits: a batch that makes the viewer a Spirit shows `SpiritMoment.tsx`; a Spirit holding priority gets `SpiritPanel.tsx` with ectoplasm and haunt actions (`haunt.ts`); the run page lists the ways back (`RevivalNote`).
- Falls and phases hang a band under the top bar, never for a snapshot: another player's fall (`FallBanner.tsx`) in the words of the log and for a screen reader too, not the viewer's own nor the fall that ends the game; a boss phase that begins (`PhaseBanner.tsx`).
- A cost a rule drew anew (`ObjectView.cost_now`): a pip strip over the printed cost (`CostNowMark.tsx`), "Costs now" in the preview, and the hand's Mana reason reads it; a hero's pod carries the round's colours (`PlayerEffect::CostColorsDrawn`).

## Reviewing cards

`/review` is the one place where a player reviews the cards that need attention ([cards-dsl.md](cards-dsl.md), Read tier; endpoints in [server.md](server.md), Reads): `?deck=<id>`, `?precon=<code>`, `?mine=true` (the account's decks) or none (every card waiting for a first read). `/read` with the same parameters forwards to it, and every link to reading or checking cards opens it (`readPath`).

- Items (`features/reads/review.ts`, pure): To read is the `ReadQueue` (drafts that run Unverified or take more reads). To check is the target's cards played partly or wholly by hand (`useCheckCards`), less those to read; with no target there is no To check.
- `ReadPage` (route `review.tsx`) sends a visitor signed out to sign-in and tells a server without accounts. `ReadView` has the progress (`progressOf`) and, from `lg`, a list beside the card (`ReviewList`), below it a bar with Previous and Next. A verdict or Checked opens the next open card.
- A card to read (`ReadCardView`, `useReadCard`) shows its `ReadSheet` (each Oracle clause beside the game's words, `engineWords`; a row's tone is an icon and words with a `support-*` edge), then "Reads right" or "Reads wrong" with a note of at most 280 characters. A card to check (`CheckCardView`) shows its line-marked Oracle text (`LineMarksList`) and the reasons.
- Wording-only bulk (`BulkApprove`): the cards `GET /api/reads/bulk` lists (every differing clause matches by wording alone) are approved together by `PUT /api/reads/bulk`, after a dialog that shows each pair with the changed words marked. `/read/bulk` (`features/bulk-reads`) lists every such card grouped by rule.
- Keys: `reviewKey`, listed behind ? (`ReviewKeys`). The verdict buttons stay `aria-disabled` for `READ_DELAY_MS` (2 s) after a draft appears, so nobody judges a card unread.
- While the server still judges drafts (`judging` over 0 in `ReadQueue` and `BulkReads`) the lists show what is ready with how many are still being checked (`JudgingNote`), ask again every `JUDGING_RETRY_MS` and grow in place (`grownQueue`): the open card stays, and a list is not called finished before.
- The server keeps the verdicts; the browser keeps the current card and the cards checked per queue (`localStorage`). A 409 `stale_read` offers to load the new version. After Reads wrong the screen offers to play the card by hand when a deck is reviewed, else a link to `/decks/unvalidated`.
- `ReadDialog` is the card to read in a dialog, without its picture. The table's pinned preview offers "Read its rules" to a signed-in player for a card on a read or with clauses by hand (`readableOf`); the dialog lives in `CardPreview` and reads its client from `ReadsApiContext`.

## Learn

`/learn` (`features/learn/LearnPage`) shows the course of [tutorial.md](tutorial.md) (steps, anchors, gate, coach and tours are there) as a numbered path whose next lesson is the one primary button, then the manual-panel lesson and the page tours (`tutorials.ts`). Done marks are kept per browser (`localStorage` `learn-done`); the Play page's `LearnCard` counts them for a newcomer and goes once the course is done or a quick game was made in this browser.

- A lesson: `startLesson` posts `POST /api/tutorial {lesson}` ([server.md](server.md), Tutorial table), keeps `sessionStorage` `tutorial:<game>` and the tab's practice seat (`practice:seat`, sent as `replaces` by the next start, so a tab has one practice game), and opens the seat link.
  - Leave lesson and Back to lessons close the socket and post `POST /api/tutorial/end` (kept alive); Restart and Next lesson close the socket and start the next game in its place.
  - `GamePage` wraps that game's session in `lessonSession` (no saved preferences, `SessionDeps.savedPrefs: false`) and mounts `LessonHost` with the `Coach`; a lesson's finished game stays on its table under the coach's last card.
- The manual panel: `lessons/manual.ts` on the `mana` lesson's table; its do steps allow `manual` (the gate lets `Session.manual` through) and are done when the Commands panel shows or the seat's own `ManualAction` is in the log.
- Page tours (`pageTours.ts`): `PageTourHost` in the root layout watches `pageTourStore` and loads the tour (`PageTour`) with its first stop. There is one tour per page, in parts by path; `startPageTour(id)` opens the part of the current page, and the next part starts when its page opens. The lexicon's tour holds the dialog open and modeless while it runs (`lexiconStore.held`).

## Dev routes

Every `/dev/*` route exists only with `import.meta.env.DEV`; `devBuild.test.ts` fails if a fixture marker or card name reaches the production bundle, and each route has a test that it answers "not found" when DEV is off. By hand: `pnpm build && ! grep -r dev-table-fixture dist`. The parameters and their values are read in the route's `*Search.ts`; most pages take `view` for their states (`list`, `empty`, `loading`, `error` and their own).

| Route              | Stands for                                                                                                                                                                                                                |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `/dev/table`       | the real table over `features/table/dev/fixture.ts`, answered by `fixtureSession` (`dev/devGame.ts`); see below                                                                                                           |
| `/dev/asks`        | the real table at the moment a question of a real card was asked: `web/bench/asks.mjs` hands it the records of `question_words asks` one by one (`dev/DevAsks.tsx`; [ui-measure.md](ui-measure.md), What a question says) |
| `/dev/deal`        | a real game dealt from a description or a named flow (`flow`, `seat`) by the dev table server ([testing.md](testing.md), Dev table)                                                                                       |
| `/dev/lobby`       | the lobby over made-up decks (`dev/deckFixture.ts`), its seats, viewer (`me`, 0 is the host), rules and mode set by the address                                                                                           |
| `/dev/builder`     | the real builder over `builder/dev/fixture.ts` and in-memory servers; `deck` picks the case, `cards=real` searches a running server                                                                                       |
| `/dev/accounts`    | the real Accounts page as the admin over an in-memory list (`admin/dev`); `many=1`, `names=long`                                                                                                                          |
| `/dev/precons`     | the real precon page over `precons/dev/fixture.ts` (every check state); `view`, `account=1`, `play=refused`                                                                                                               |
| `/dev/unvalidated` | the real not-validated page over `decks/unvalidated/fixture.ts`, signed in; `view`                                                                                                                                        |
| `/dev/read`        | the real review screen over `reads/dev/fixture.ts` and `reads/dev/checkFixture.ts` with one wording-only offer, signed in; `view`                                                                                         |
| `/dev/read-bulk`   | the wording-only page over `bulk-reads/dev/fixture.ts`                                                                                                                                                                    |
| `/dev/support`     | the real Card support page, signed in, over `cardSupport/dev/fixture.ts`; `view`                                                                                                                                          |
| `/dev/decks`       | the real Decks page, signed in, over `decks/dev/fixture.ts` and deck groups in memory; `view`                                                                                                                             |
| `/dev/play`        | the real Play page over `browser/dev/fixture.ts`; `view`, `account=1`; a Join is refused as full                                                                                                                          |
| `/dev/games`       | the real My games page, signed in, over `games/dev/fixture.ts`; `view`                                                                                                                                                    |
| `/dev/replay`      | the real replay page over a replay in memory; `game` picks a recorded game (`replay/dev/films.ts`); `step`, `seat`, `play`, `moment` and `by` as in a replay's address; `view`                                            |
| `/dev/stats`       | the statistics pages over the wire fixture ([player-stats.md](player-stats.md))                                                                                                                                           |
| `/dev/delve`       | every state of a run ([Delves](#delves))                                                                                                                                                                                  |

What `/dev/table` takes (`devSearch.ts`):

- Seats, board, mode, step, stops, a prompt (`DEV_PROMPTS`) and boards of a size (`permanents`, 8 to 60 a seat; `bare=1` empties every board); real pictures (`cards=real`).
- An effect (`fx`, and an Effects button in the top bar's tool slot `bar-tools`, in its flow so it covers no control) and scenes (`dev/*Scene.ts`), such as `doing=1`, which puts what resolved abilities leave behind on real cards, and `holds=1`, one permanent for each thing a card can hold or stand for.
- Two teams (`teams=2v2 | 2hg`) and a boss fight (`boss` minions, rules from `dev/bossContent.ts`, the boss's side attacking every hero: `withBossAttack`; `spirit=1` makes the viewer a Spirit with no permanents or hand).
- The result page (`result=won | lost | draw | team`, `dev/endScene.ts`) and the layout script (`script=layout`, [Holding still](#holding-still)).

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

- `E2E_SERVER_PORT` and `E2E_WEB_PORT` override the ports (`e2e/ports.ts`); the dev server for `/dev/table` listens on `E2E_DEV_WEB_PORT` (web port plus 1000). `E2E_REUSE=1` keeps running servers; `E2E_BUILT=1` serves the `dist` that is there; `E2E_TRAIL=1` prints every answered decision.
- `e2e/seeds.ts` gives each server an engine seed (`MTG_SEED`, [server.md](server.md#configuration)); a failed Commander or precon run attaches `seed.txt`; `E2E_SEED=<n>` replays one.
- `pages-full.spec.ts` holds the pages outside the table at five sizes with their fullest scenes: nothing cut off, no two controls over one another, the wanted action in the window, and nothing moves when the games, decks, precons or cards to read arrive late. A new page gets an entry in `FULL` and, when it loads a list, in `LATE`.
- Every spec imports `test` and `expect` from `e2e/test.ts`, which closes each browser context it opened.
- A page that takes clicks keeps one window size from its first frame: a spec that checks several sizes uses a page of its own (`fitsOnItsOwnPage`), one that plays opens its contexts at its size (`createAndJoin(…, viewport)`), a swept live seat continues in a new page (`reseat`), and a press after a resize goes by keyboard (`afterResize`).
- A failed test keeps its trace in `web/test-results/<test>/trace.zip` (`pnpm exec playwright show-trace <zip>`).
- On NixOS set `CHROMIUM_PATH` to a Nix-built chromium.
- `full-game.spec.ts` (`driver.ts`) plays both seats through the real UI: a seat waits for a new `data-decision-id`, reads its legal cards (`data-highlight="legal"`) and answers with real clicks, no sleeps (`pressShown` for fanned piles). A window is idle (`isIdle`) when nothing but lands is legal.
- `fit.spec.ts` sweeps the six sizes of [ui-design.md](ui-design.md) and more, down and back up, over a real game and `/dev/table` from 2 to 40 seats in both themes.
- `decision-home.spec.ts` measures every kind of question at three sizes: one home each, answers in view, the dock never scrolls, nothing else moves; on a phone the payment sheet is at most 330 px.
- Stillness: `dock-stable.spec.ts` watches the controls dock frame by frame through the layout script and every pace control, `pod-stable.spec.ts` every pod and tile across device pixel ratios and resizes. `table-rests.spec.ts` watches every layout with 3 to 40 permanents a seat at seven windows and zooms: a size that follows from itself shows only at some boards and heights, so the other two, with one full board at a few common windows, do not see it.
- `dev-pages.spec.ts` holds `/dev/decks`, `/dev/play` and `/dev/replay` to the layout rules; `ux-fit`, `ux-flow` and `playtest-fit` hold single defects; the other specs hold the feature their first line (`Goal:`) names. `bank.spec.ts` needs `E2E_ACTIVE_SECS` (and `E2E_EXTENSION_SECS`, default 4).
- `header-fit.spec.ts` holds the header from 1920 to 360 px: nothing cut, every tab in the row or under More (from 1280 px only the rare ones).
- `reach.spec.ts` (`reachAudit.ts`, `SCREENS`) is the reach gate over 27 screens: every control drawn is at least 90 % inside the window and its clipping boxes and a press lands on it; no text cut by a box that neither scrolls nor ellipsizes; no sideways scroll. Board and hand cards are judged by the fit specs (`TABLE_CARDS`); deliberate layers cover nothing (`OVERLAYS`). Words a screen reader skips count too, and a word cut to less than 26 px before its ellipsis is a finding.
- `layout.spec.ts` is the layout gate of [ui-design.md](ui-design.md) (Definition of done): every page without an account and the dev routes for the others, in both themes at the six sizes and `EXTRA_SIZES` (`layoutAudit.ts`: `measure`, `problemsOf`). A page that fits never scrolls down from its `fitsFrom` width; no lane lies over another. `exempt` names what is cut on purpose; under a decision sheet the stops judge it open and folded. A stop with `shots` is screenshotted into `E2E_SHOTS_DIR`.
- `paint-marks.spec.ts` holds the marks of the table to what a browser paints ([ui-design.md](ui-design.md), Definition of done; `paintAudit.ts`, the list in `paintMarks.ts`): `paintsOf` takes the picture with a mark, without it and with its badge painted flat, and `faultsOf` names the faults. `withPictures` draws made-up card pictures, so both faces are judged without card data. `arrowsOf` reads every arrow along its line and at its head (3:1 over `MIN_ARROW` of it, `FAINT` for an attack between two other seats), and `heldAt` stops the pulses at three moments.
- Database specs need `E2E_DATABASE_URL` (a scratch database); the config then starts a second server (8302) and preview (5302), and without it they are skipped. `accounts.spec.ts` (Decks, My games and the builder through `layoutGate.ts`) needs card data (`mtg-cli ingest`, or `create database … template magic`); `admin.spec.ts` marks the owner admin with `psql`; `settings.spec.ts` needs no card data. The accounts server runs with `MTG_REGISTER_PER_IP=10000` ([server.md](server.md#configuration)).
- Card-data specs (`mtg-cli ingest` and `compile`): `precon-game.spec.ts` (precons through the UI to turn 9, four seats to turn 6), `commander-four.spec.ts` (four precons at 12 life, `E2E_LIFE`, on a pinned seed until `E2E_TURN_CAP`, 60; `E2E_DECK=owner` uses `crates/mtg-testkit/tests/fixtures/decks/owner.arena.txt`), `delves.spec.ts` (a delve to its first loot through `MTG_TEST_HOOKS`), `card-prefetch.spec.ts` (a seat's page never asks for a card only the other deck holds) and `by-hand.spec.ts` (the by-hand mark and `h` at 1440x900 and 390x844).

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
