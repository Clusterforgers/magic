# Server

The `mtg-server` crate: one actor per game behind an axum REST and WebSocket transport, with Postgres persistence, accounts and the pace of play. Routes are registered in `server.rs`, bodies are `mtg-protocol` types.

| Looking for | Section |
|---|---|
| How a game runs, who closes it | [Shape](#shape) |
| Threads, slow or hung moves, `/healthz` | [Game work](#game-work) |
| Sockets, close codes, origins, rate limits | [Transport](#transport) |
| What a crash or restart keeps | [Persistence](#persistence), [Resume](#resume) |
| Why a stored game fails after a card change | [Deck check](#deck-check) |
| Sign in, throttling, admins, deleting an account | [Accounts](#accounts), [Admin](#admin) |
| Lobbies, join codes, seats, teams, Play again | [Open games](#open-games), [Choosing a deck](#choosing-a-deck) |
| Who may watch or replay | [Spectators](#spectators), [Replays](#replays) |
| Server bots | [Bot seats](#bot-seats) |
| Tournaments, Delves | [Tournaments](#tournaments), [Delves](#delves) |
| Card search, pictures, decks, precons | [Cards and decks](#cards-and-decks) |
| Verdicts on drafts, each reader's share, fix marks, what judging costs | [Reads](#reads), [Shares](#shares), [Judging](#judging), [Fix marks](#fix-marks) |
| Why a seat was asked or passed for | [Windows](#windows), [Dwell](#dwell) |
| Clocks, the bank, what answers at zero | [Response clocks](#response-clocks) |
| Environment variables | [Configuration](#configuration) |
| Where a new test goes | [Testing](#testing) |

Elsewhere: wire contract [protocol.md](protocol.md), client [web.md](web.md), rules engine [engine.md](engine.md), releases [deploy.md](deploy.md).

## Shape

- `spawn_game` starts a game in its lobby, `resume_game` rebuilds one from its log. Both return a cheap-clone `GameHandle`.
- One task per game owns the `Engine`, the `EventStore` and a bounded queue per seat. A full or closed queue drops that client, which reconnects for a snapshot, so the actor never waits. The transport maps a credential to one seat and the actor trusts it.
- A step checks the seat, the `DecisionId` and legality, applies the answer, projects for the connected seats and appends to the store. Only then does it send the events, the next `Decision` (to its seat only) and `GameOver`. A store or projection failure restores the engine from its `Checkpoint` and answers `Error{Internal}` without details.
- Snapshots and batches are built per `PlayerId`. Each side somebody watches from (`Seats::followed`) is one more `Viewer`: a batch is projected once for it and queued to everyone there (`Seats::send_followers`). A spectator is no seat: never in `connected`, no clock.
- The lobby has no engine until every seat has sent `Ready` (not stored; it outlives a connection). The last `Ready` creates the engine and broadcasts the opening events from seq 0; on failure a repeated `Ready` retries.
- `ServerMessage::Lobby` lists every seat after each change. An open seat blocks the start.
- `Presence` (`presence.rs`) and `Deciding` (`Running::deciding_news`, a held-back dwell told as `Priority`) are sent when they change and never stored or hashed. A joining client hears `Deciding` after its snapshot.
- A seat of a recipe's game needs a deck before its `Ready` counts (`SeatDecks`, Choosing a deck); a bare setup (`Registry::register`) needs none.
- `Registry` holds live games by random v4 `GameId`. A seat token is 256 random bits kept only as its SHA-256; `authenticate` compares every seat so timing tells nothing. `MTG_MAX_GAMES` caps creation (503 `server_full`).
- Lists never wait on a busy table. The actor publishes its status after every command (`GameHandle::glance`); the game browser, admin list, `describe` and the janitor ask each table with `status_within` (`STATUS_WAIT`, 150 ms, all at once) and fall back to the published status.

The janitor sweeps every 30 s (`Retention`):

| Game | Closes after |
|---|---|
| Finished | 10 min |
| Lobby that never started (`lobby_after`) | 1 h |
| Started, no person at a seat and no answer (`abandoned_after`); an all-bot game has only this rule | 1 h (`MTG_IDLE_CLOSE_SECS`) |
| Bots and people, no person connected, however the bots play on (`bots_alone_after`) | 15 min (`MTG_BOTS_ALONE_SECS`) |
| Practice game with no learner connected (`practice_alone_after`; Tutorial table) | 3 min (`MTG_PRACTICE_ALONE_SECS`) |

Closing sends 1001 and marks the record `expired` or `finished`. A game that gains a person or an answer during the sweep is kept.

## Game work

Nothing whose time depends on a card, a deck or a game runs on the runtime's workers, so the sockets, `/healthz` and the other games answer whatever one computation does. Costs: [performance.md](performance.md), Game work.

| Computation | Where |
|---|---|
| Moves, auto passes, clocks that run out, views, forecasts, the words of a question, snapshots, manual actions, take-backs | Game pool, as one work of the game (`table.rs`, `game_pool.rs`) |
| Resume and the rebuild after a lost log or a given-up work | Game pool, with four times the limit (`RESUME_LIMITS`) |
| Bot answers | Blocking threads under the thinking slots (`Thinkers`), each with a deadline |
| Deck checks and lists, precon index and pages, card libraries, reads, the end of a Delves fight, counting an ended game | Blocking threads (`cards::off_runtime`) |
| Films of ended games | A thread of its own each, one at a time (`films/shoot.rs`) |
| Recipes, fingerprints and format checks when a game is made or loaded, Delves folds | Runtime workers: one pass over the deck or the run, with no words and no search |

- The loop of a game (`table::play`) stays on the runtime and does one task at a time: a command, a clock that ran out, a held-back manual action, clients that left. The actor goes to the pool whole, as a future. Each poll takes one of the pool's slots (`MTG_GAME_THREADS`, handed out in the order games ask) and runs on a blocking thread. A wait for the database holds no slot.
- **Slow.** A work that computes for `notice` (1 s) gives its slot to one of 8 spare threads and the table hears `Working{Started}` ([protocol.md](protocol.md), Long moves). When the spares are used up, slow threads keep their slots.
- **Given up.** At `limit` (`MTG_MOVE_LIMIT_SECS`) the game goes on from the copy the loop kept (the actor without its log, which the store still holds). The seat hears `Error{Unfinished}`, every pending decision is asked again under its id, and clocks get the lost time back. A clock's own answer is tried again after 60 s. A panic is treated the same.
- **While saving** a work is never given up. One that had saved before it hung stands: the game is rebuilt from the log and everyone gets a snapshot. The words of the next question are computed before the save, so a card whose words never end stops the move that leads to it.
- **Too much at once.** A move that sets off more events than one may ([engine.md](engine.md), Bounds) is taken back and its seat hears `Error{Unfinished}`.
- **Full.** A game whose log holds 250,000 events (`WorkLimits::events`; about 1.1 kB each, so 275 MB) takes no more plays: answers, manual actions, yields and the answers of its clocks are refused with a sentence that says so and the question is asked again. Taking back, going back, conceding, chat and watching stay open, so its players shorten it or end it; the server does neither, and a bot asks again without conceding. The other games never notice.
- **Threads left over.** A thread cannot be stopped from outside, so the loops that can run long ask whether their work was given up and end it. Until the next one asks, the work runs on beside the pool, holding no slot; it can neither write to the store (`Ticket`) nor reach a client (`Seats::take_over`). With two of a game still running its moves are refused unheard until one ends, with four also joins and concessions, so one game costs at most four threads.
- A bot whose join or answer was given up waits 5 s and tries again; it concedes after eight given-up answers to one question.
- When a game begins or is resumed, one thread of the server words the cards of its decks and the clauses of their questions before a move asks for them (`words_ahead.rs`; [performance.md](performance.md), Questions).
- `/healthz` answers `ok`, `ok (N slow, M given up)` while games compute for long, and 503 `stuck: …` once slow threads hold every slot, which only a restart is sure to end. No answer at all means the runtime itself is stuck.

## Transport

`Server::new` keeps games in memory, `Server::open` also records them. Errors are `{error, message}`. Every response is `no-store` (pictures set their own) and `nosniff`; JSON is gzipped for clients that accept it. A request that changes something runs to its end even when the client leaves before the answer (`api::to_the_end`).

- `POST /api/games` takes `{format, seats, visibility?, held?, house_rules?}`: at most `GAME_BODY_LIMIT` (256 KiB), unknown fields refused, two or more seats, a server-random seed.
  - `visibility` is `public` or `invite` (default). The first `held` seats get a token (default all), the rest are open.
  - A seat's `deck` is a demo deck id, `precon:<code>`, a `random:` pool, or for seat 0 the creator's stored deck; without one it is chosen later. A seat may be a bot (Bot seats).
  - Errors: 400 `unknown_deck`, 422 `deck_blocked`, 400 `unsupported_format`.
- The origin guard (`origin.rs`) covers the sockets and every method but GET, HEAD and OPTIONS. A request without `Origin` passes; else the origin must be in `MTG_ALLOWED_ORIGINS` or name the `Host`, or it is 403 `forbidden_origin`. CORS answers listed origins only, with credentials.
- `GET /ws/{game}/{token}` is a seat's link, `GET /ws/{game}` the seat bound to the session's user, `GET /ws/{game}/watch` a spectator's. A socket checks the origin, then the credential (one 404 for unknown game, malformed id and wrong token), then expects `Join` ([protocol.md](protocol.md), Sync contract). A wrong version gets `Error{UnsupportedVersion}`, a foreign game `Error{UnknownGame}`, else `Error{BadMessage}`, each closing with 1002.
- A second socket for a seat replaces the first. A closing socket drops its queue and never calls `leave`.
- `POST /api/client-errors` takes a `ClientErrorReport` (16 KiB at most, unknown fields refused), cuts every field, drops the path's query and logs it at warn; nothing is stored. Ten reports per address per minute (`client_errors_per_ip`), then 429.
- Shutdown (SIGTERM, ctrl-c) stops accepting, sends every socket 1001, waits up to 5 s, then abandons what is open.

Limits per socket: `Join` within 10 s; frames and messages of 64 KiB; a burst of 40 messages, then 20 per second (the client paces under it, `web/src/net/pacer.ts`); 5 malformed messages in a row; a ping every 20 s and a close after 60 s without a pong.

| Close code | Meaning |
|---|---|
| 1001 | Server stopping, or the game left the registry |
| 1002 | Bad handshake or protocol error |
| 1007 | Text frame that is not UTF-8 |
| 1008 | Policy: rate limit, malformed run, no `Join` in time |
| 1009 | Frame too big |
| 1011 | A server message could not be serialised |
| 1013 | Dropped as too slow, no pong, or the table is busy with a long move: reconnect |
| 4000 | Replaced by a newer socket of the same seat: do not reconnect |
| 4001 | The seat was taken away: its token opens nothing, do not reconnect |
| 4002 | The host closed the game before it started: do not reconnect |
| 4003 | An admin ended the game (`EndedByAdmin` first): do not reconnect |

## Persistence

- `PgEventStore` implements `EventStore` over `game_events` (primary key `(game_id, seq)`). An append is one transaction under a per-game advisory lock that checks the log ends at `from_seq`: a gap, repeat or lost race returns `OutOfOrder` and writes nothing. Reads detect gaps and undecodable events (`StoreError::Corrupt`). There is no foreign key to `games`, so a log can be stored first.
- **What a crash may lose.** A table waits for the disk once, for its result. The other writes of a game run `SET LOCAL synchronous_commit TO OFF` (`pg_store::unflushed`), so their commit returns at once and a database crash (not a server crash) can lose the last ~0.5 s of them. A crash loses the end of the database's log and nothing before it, so a write survives whenever a later one does: no event of a game outlives the recipe it started under.

| Write | Commit | A database crash may lose |
|---|---|---|
| Events (`append`, `rewind`) | does not wait | the last moves; the game resumes before them |
| Lobby decks and teams, the start (`set_start`, `mark_running`), a seat's first join | does not wait | the change; boot repairs a status behind its log |
| The server's own `wrong` verdict | does not wait | the verdict; the next failure writes it again |
| The film of an ended game | does not wait | the film; the next start makes it again |
| The result (`mark_finished`), an end by an admin, a failure | waits | nothing; every event before it is on the disk with it |
| A new game, a seat taken or left, accounts, decks, a player's verdicts | waits | nothing |

- The table sees the last move while the result is written and hears `GameOver` once it is, so a client that saw it can trust the record.
- The games have connections of their own (`GAME_CONNECTIONS`, `Server::open_beside`), so a move never waits for one a page holds. An append of 100 ms or more is logged with what it waited for (`slow append`; [performance.md](performance.md), Game writes).
- Every transaction starts through `mtg_db::begin`: `sqlx` gives a connection back to its pool with the transaction open when a start is dropped before the answer, and later writes on it are lost. Clippy refuses the other ways (`clippy.toml`).
- Migrations (`crates/mtg-server/migrations`) are tracked in `_mtg_server_migrations`, apart from `mtg-db`'s `_sqlx_migrations`, so both crates migrate one database in any order; the table name is an on-disk contract. `mtg_server::migrate(&pool)` runs them.
- `games.status` is `lobby`, `running`, `finished`, `expired` (dropped by the janitor or closed by the host), `failed` (boot could not load it) or `aborted` (an admin ended it).
- `Registry::create` writes game and seats in one transaction before the actor exists. The actor's `Recorder` notes each seat's first join, the start and the end. A failed write is logged and never stops a game, since the log is the truth and boot repairs a lagging status.
- `GameRecipe` is the only way to build a `GameSetup` (which holds an `Arc<dyn FormatRules>` and cannot be stored). Its JSON is an on-disk contract: unknown fields are refused and a new field is left out at its default, so older recipes read unchanged. It is written at creation and rewritten at the start with the chosen decks.
- `DeckRef::Oracle` names library, commanders and companion by oracle id with each line's printing, which only labels the card (`ObjectView.identity.printing_id`) and is outside fingerprint and state hash. A Commander seat without a deck holds a stand-in (`DeckRef::Demo {id: "commander-stand-in"}`, a legend and 99 Forests, or `commander-stand-in-<n>`) that cannot be ready.

### Resume

- `Server::open` loads every `lobby` and `running` game oldest first, rebuilds the setup from the recipe, checks the seat rows and calls `resume_game` with the stored digests, so old tokens open the same seats. A game whose log shows it ended is only corrected to `finished`.
- A game is marked `failed` when its recipe, seat rows or log do not load (a replay panic included), a deck or card changed or is gone, or it had started with an unheld seat. Only an unreachable database stops boot. A `failed` game is never retried or loaded (fix the row and set `running` by hand), so its tokens and sockets answer 404.
- A failure has two texts: `failure`, the operator's detail, also logged; `failure_reason`, one sentence for players from `Cause` (`registry/cause.rs`). My games shows "This game could not be restored, so it cannot continue." when there is no reason.
- **A log that moved.** A save that finds the log ending elsewhere than the game (`OutOfOrder`: a database crash lost the last events, or another server wrote) reloads the running game in place (`reload.rs`).
  - The log is replayed as on a resume and what the replay runs past is saved. Seats, stops, yields, extensions and turn times stay.
  - Every seat and spectator is shown the table as stored (a `Snapshot` marked `rewound`, so the client drops the later log lines) and is asked its decision again under a new id. The seat whose move found it also reads that its answer was not used (`Error{StaleDecision}`). A take-back or go-back that finds it ends as `Withdrawn`.
  - A log that does not load leaves the game as it was: the move is refused as not saved and the next one tries again.
- **A slow boot.** The boot waits for one slow game at most a third of the limit, and after three such games 1 s each. A game that takes longer is rebuilt in the background (`ResumeReport::late`) and joins the others when it is done; past four times the limit it is marked `failed` (`Cause::TooLong`).
- A lobby returns with its visibility, join code and claims, nobody ready; past `Retention::lobby_after` (database clock) it becomes `expired`. A running game gets a fresh `abandoned_after`.
- The lobby's teams and chosen decks are written into the stored recipe at once (`GameRecords::set_lobby_teams`, `GameRecords::set_lobby_recipe`, `SeatDecks::lobby_recipe`). A restarted lobby returns every seat on its deck with its printings, by-hand cards, companion, Attractions, stickers and Satchel (`DeckRef::Oracle.note`), and its teams as a draft.

### Deck check

- A new recipe stores a `DeckFingerprint` per seat: the SHA-256 of a canonical, versioned text of the ordered engine cards (`v1:<64 hex digits>`) plus commanders and companion. `Engine::resume` applies stored events as facts, so without it a log could replay under other cards silently.
- `GameRecipe::build` recomputes it and fails with `RecipeError::DeckChanged` for the first seat whose cards differ in any field, order or size; resume marks the game `failed`. A recipe without fingerprints resumes unchecked, with a warning.
- It covers the engine's definitions, so an edited card record, rules file or `card_rules` row, or an engine that carries more of a card, fails the game at the next boot; seed and format rules are not covered. A new `CardDefinition` field must be left out of the JSON at its default, or every fingerprint changes.

### House rules

- `house_rules` (`HouseRules`, [engine.md](engine.md), House rules) is optional per rule; an absent rule keeps the format's. A value out of range or a handicap beyond `seats` is 400 `invalid_request` with the rule in `field` (`handicaps[1].starting_life`); an unknown rule or wrong type is 400 without one.
- The rules are part of `GameRecipe`, left out while none is set. Resume and replay play under them; a stored recipe with rules out of range fails with `RecipeError::Setup`.
- A recipe without `free_mulligans` stands for one in Commander and none in Normal, whatever its seats; a boss fight has one at any size (`format::Delve`). The stored form of a game whose table has another number (CR 103.5c) names it (`GameRecipe::to_stored`), and an older one keeps its own as a house rule (`GameRecipe::from_stored`).
- Deck lists are open unless `open_decks` is false (`RuleSet::open_decks`). A new game's stored form says so (`"open_decks": true`), and a stored recipe without the word keeps its lists hidden, in a resumed game, a replay and "Play again" alike. Tournament matches (`match_rules`) and boss fights (`mtg-campaign` `fight.rs`) hide them: an opponent's deck there is met in play, and an unchanged precon stays public.
- The deck check of the lobby is judged under them ([deck-check.md](deck-check.md), The engine's check). Every seat sees the rules.

## Accounts

- `username_key` is the lower case and unique. A session is the SHA-256 of its cookie token. Without `DATABASE_URL` every account endpoint answers 503 `accounts_unavailable` and games are guest-only; a database failure is 503 `unavailable` and costs no throttle budget.
- A username is 3 to 32 ASCII letters, digits, `_` or `-`; a password 10 to 128 characters, compared byte for byte. Passwords are Argon2id PHC strings (default the OWASP minimum: 19 MiB, 2 passes, 1 lane), hashed on `spawn_blocking` behind a semaphore (`AuthConfig::hash_jobs`).
- Login hides whether a username exists: unknown name, wrong password and rule-breaking input get one byte-identical 401, and an unknown name costs one Argon2 check against a stand-in hash. Registration says "taken". `register` answers 403 `registration_closed` before the body when `MTG_REGISTRATION=closed`. `GET /api/auth/options` is the one public hint: whether registering is open.
- An unparseable body on a password route is 400 `invalid_request` with one fixed message. Messages state the rule, never the input; passwords, tokens, digests and hashes never reach logs or `Debug`.
- The cookie `mtg_session` holds 256 random bits as hex: `HttpOnly; SameSite=Lax; Path=/; Max-Age=2592000` (30 days), plus `Secure` with `MTG_COOKIE_SECURE=1`. Expiry is absolute by the database clock; an hourly task purges expired rows. A sign-in that presents a session ends it.
- Throttling is in memory (`throttle.rs`); the budgets are `AttemptLimits::default` (`config.rs`), and over one the answer is 429 with `Retry-After`. Per 15 minutes: failed logins per address (30) and per username (10), registrations per address (10, `MTG_REGISTER_PER_IP`). A login counts at its start and is returned on success or server failure; past the limit even the right password is refused. IPv6 counts by /64; past 50 000 counters new keys go unlimited until a sweep.
- The client address is the socket's peer; behind proxies `MTG_TRUSTED_PROXIES=n` takes the `n`-th `X-Forwarded-For` entry from the right.
- Settings routes (change password, delete account) need the current password, checked and counted like a login. A password change deletes the account's other sessions in the same transaction.
- Deleting an account is one transaction (`Accounts::delete_user`): `delete_all_of` on `DeckRepo`, `FixMarkRepo` and `ReadRepo` (no foreign keys there), then the `users` row, which cascades to sessions and unbinds seats (`ON DELETE SET NULL`). After the commit `Registry::forget_user` releases its lobby seats, closes lobbies it hosts and leaves other seats tokened but unbound, so the game waits on its clock as for any absent player.

### Admin

- `users.is_admin` marks the accounts that make the others. Each start sets it from `MTG_ADMIN_USERNAMES` and `MTG_ADMIN_USERNAME`, which hold the whole list (an invalid name refuses the start; [deploy.md](deploy.md), Accounts).
- Every admin route reads `is_admin` from the database on each request, before the body: 503 `accounts_unavailable`, 401 `unauthenticated` (a bad cookie is cleared), 403 `forbidden`.
- `POST /api/admin/users` follows `register`'s rules whether registration is open or not, starts no session, and counts against a per-admin budget (`AttemptLimits::admin_creates_per_account`).
- `POST /api/admin/users/{id}/password` and `DELETE /api/admin/users/{id}` answer 404 `unknown_account` and 409 `admin_account` before the body; no admin account can be deleted, by itself or another. A reset also deletes the account's sessions, in one transaction (`Accounts::reset_password`).
- `GET /api/admin/games` lists every lobby and running game, tutorials included, newest first (`Registry::admin_games`). `POST /api/admin/games/{id}/end` takes `{reason?}` (at most 200 characters) and answers 204, also for an ended game.
- Ending (`Registry::end_by_admin`) runs under the game's `Entry::turn`. The actor refuses if the game has a result, else sends `EndedByAdmin{reason}` to every seat and spectator and stops. The record becomes `aborted` with `end_reason`, the entry leaves with `Removal::EndedByAdmin` (close 4003) and bots stop. My games leaves an aborted game out.

### Seats and accounts

- `seats.user_id` is unique per game. A signed-in create binds seat 0 to the creator, and the first signed-in join through an unbound seat's link binds that seat. One guarded `UPDATE` decides (`Registry::bind_seat`), so a bound seat never changes hands; a failed binding is logged and never stops the join. Old links keep working, and another account using a bound seat's token plays like a guest.
- `GET /api/me/games` lists the user's `lobby`, `running`, `finished` and `failed` games, newest first, at most 100. A deck drawn at random or a built-in one is named only once the game has started, and `failure_reason` reaches seat holders only.
- `DELETE /api/me/games/{id}` hides a failed game from the user's list (204) by marking their seat `hidden`; anything else is 404.

## Open games

A game has a visibility and each seat a state, so a visitor can claim an open seat by the game's id or join code. How it looks: [ui-design.md](ui-design.md), Game browser and lobby.

- A public game in its lobby is listed; an invite game (the default) is reached only by its links and code. The host (seat 0) may change it before the start.
- A seat is `Issued` (token made with the game), `Open` (no token, no account, empty name) or `Claimed` (a join took it). A `CHECK` ties an open seat to a null `token_digest` and no account.
- `Registry::claim` gives the first open seat and returns its token (the only time it is in clear); an account already seated gets its seat back with `token: None`. `Entrance::Listing` (a game id) reaches public games only, `Entrance::Code` any; `ClaimError::Started` is judged before `Full`.
- A seat stays held while its holder is away. Only `leave`, the host's `release` or closing, and lobby expiry free it.
- `Registry::release` (host) reopens a claimed seat: the token dies, the account is freed, the connection closes (4001), `Ready` and stops reset. Other seats get 409 `not_claimed`; a seat number over 11 or written with a sign or leading zero is 404.
- `Registry::close` (host, `DELETE /api/games/{id}`) ends a lobby: the actor refuses any later `Ready`, the record becomes `expired` and the sockets close with 4002.
- Claims, releases, visibility changes, closes and `bind_seat` of one game run one at a time (`Entry::turn`). A claim writes the row (guarded by `state = 'open'`), then the actor, then the slot; a failed write changes nothing.
- `Registry::lobbies()` returns public unstarted games, newest first, at most `MAX_LISTED_LOBBIES` (50), without token, code or link. `GET /api/lobbies` marks a row `seated: true` for the visitor who holds one of its seats, so a player always finds their own lobby. A Commander row names its commanders.

**Teams.** `PUT /api/games/{id}/teams` (`Registry::set_teams`, the host) and `PUT /api/games/{id}/seats/{n}/team` (`Registry::set_seat_team`, the host or the seat's own player) set them; the creation request carries the first ones in `house_rules.teams`.

- The lobby keeps teams as chosen, checking only one team per seat numbered below the seat count (`Teams::validate_draft`, 400 naming `teams`), and takes back every Ready.
- At the start teams are renumbered and checked whole (`Teams::validate_for`). Teams that do not fit refuse the start in words to the last seat that pressed Ready.

**Join code and invites.** The join code is eight symbols of `ABCDEFGHJKLMNPQRSTUVWXYZ23456789` (40 bits), in clear only in `Created::code` and in the host's invites; `games.code_digest` keeps its SHA-256. `Registry::find_by_code` ignores case, spaces and hyphens and compares every digest without stopping early.

- `GET /api/games/{id}/invites` (`Registry::invites`) gives the host (seat 0, by token or by account) the join code and the links of the seats made with the game, in any tab and on any device. Another seat or a stranger is refused as for every host action, and a game past its lobby has none.
- Invites stand in clear in `game_invites` alone, apart from `games` and `seats`, so no list, replay or admin read carries them; a trigger deletes the row when the game leaves its lobby. `Debug` prints none of them (`registry/invites.rs`).

### Play again

`registry/again.rs`, `again.rs`. A finished game opens as a new lobby with the same people, decks, bots, teams, format and house rules. It is invite-only whatever the first one was: its seats belong to the players.

- `POST /api/games/{id}/again` answers `NextGame`: the table that follows, made by the first press and found by every later one, so presses at the same moment meet at one table (one lock over all of them). `GET /api/games/{id}/next` only looks, and says `null` while nobody pressed and to a visitor without a seat. An older game of the chain leads to its newest table. An account that watched a game of the chain is told the newest one in `watch` while that runs.
- Who presses first is seat 0 and so the host; the others turn along, so everybody keeps their neighbours, and bots, teams, decks and handicaps stay with their seat's player. A lobby's decks travel as the deck last chosen; one that can no longer be read is left for its player to choose.
- The seat's old credential opens the new seat: the same token digest or the same account. So a guest needs no new link, and the answer holds no secret. Nobody is ready by it; a press on Ready stays each player's own.
- A player who does not come keeps their seat until they leave it or the host frees it, as in every lobby; then the next press of theirs is 409 `seat_gone` and the seat is open to anybody with the code.
- Refused: a stranger and a bot's seat (404, as for an unknown game), a game still on (409 `not_over`), a lesson, a Delves fight and a tournament match (409 `not_again`). `AttemptLimits::again_per_ip` (20 a minute) counts the presses per address, then 429 `rate_limited`.
- `games.follows` lists the games before a table, so a restart keeps the chain. Without a database, or once a finished game left memory, the game is found in its record.

### Spectators

What a spectator sees and who may see hands: [watching.md](watching.md). What they may say: [chat.md](chat.md). Messages: [protocol.md](protocol.md), State projection and Talk.

- Any signed-in user watches any running game through `GET /ws/{game}/watch` (no permission or link). No session is 401, an unknown game 404 (`Registry::authenticate_spectator`); an unstarted game closes with 1001.
- An account that holds or held a seat (`seats.user_id`, `game_holders`) is `table_only`; one that sits down while it watches becomes so at once (`Registry::note_holder`).
- `WatchFrom` moves a spectator. From a seat it is refused with `BadMessage` unless the seat's team is out; the seat then has a second line in `Seats`, which shares its socket. Any message but `WatchFrom`, the talk and `Resync` is `Error{BadMessage}`; `Resync` closes with 1013 so the client reconnects.
- `HideHand` marks the hand in the shared `Seats` before the actor gets the message. A batch or view made for a viewer that no longer holds is dropped, and `GameActor::show_watchers` sends a new snapshot to each spectator whose view changed. `seats.hides_hand` keeps it for a restart; `users.show_hand` (`GET`/`PUT /api/me/watching`) is what a seat the account takes starts with.
- The talk (`Room`, `talk.rs`) lives in the actor and goes to whoever joins (`ChatRoom`); nothing of it is stored. `Spectators` is the one list of who watches (`Seats::spectator_news`); `sees_hands` comes from `Seats::watcher_sees_hands`.
- `GET /api/lobbies` lists, to a signed-in visitor only, the running games of either visibility after the lobbies, each `running: true` (`Registry::running`); the answer varies by `Cookie`.

### Tutorial table

- `POST /api/tutorial` needs no account and answers a running game made from the lesson's setup by `Registry::register_tutorial` ([tutorial.md](tutorial.md), Scripted table). It has no recipe, so it is never recorded or listed and is gone after a restart; it is invite only, every seat held, no clock.
- A start ends the game its `replaces: {game, token}` names and the account's earlier practice games. `POST /api/tutorial/end` takes `{game, token}` and ends that practice game (204; 404 for anything else): `EndedByAdmin` with "the lesson was left" (`registry/practice.rs`).
- Before answering, the request gives the learner the lesson's stops, so decisions never depend on saved preferences. `tutorial::spawn_bot` joins seat 1 and readies both seats, so the learner always joins a running game.
- `tests/it/tutorial.rs` plays every script and writes the traces the web lessons are tested on (`web/src/features/learn/traces/<id>.json`, `MTG_UPDATE_BINDINGS=1`).

### Bot seats

How the brains decide: [bots.md](bots.md).

- `PUT /api/games/{id}/seats/{n}/bot` with `{deck}` lets the host give an open seat of a lobby to a Normal bot (`registry/fill.rs`), so a table does not wait for a friend who stays away. It is named, stored and resumed like a bot made with the game, and the host removes it like a player who joined. A Delves fight refuses it; a game played on from a replay keeps the seat's deck. A bot stops when its `BotLife` is dropped, with the game or its seat.
- A seat of `POST /api/games` with `bot: true` is played by the server (`bots.rs`): a held seat other than seat 0, with a deck, named "Bot" ("Bot 1", "Bot 2", … for several). Its `level` is `easy`, `normal` (default), `hard` or `very_hard`. `GameRecipe.bots` lists `{seat, level}` so a resumed game hands them to bots again; a bare seat number is an Easy bot.
- `spawn_bot_seat` joins, sends `Ready` (again whenever the roster shows it not ready) and answers each decision through `GameHandle`, so every answer is checked, logged and clocked like a player's. An answer comes `ServerConfig.bot_delay` (`BOT_DELAY`, 800 ms) after the table last showed something to follow, not after each question: passes, steps and the course of a resolution show nothing (`shows`), so a spell with targets, modes and a payment is waited for once, and a choice in a resolution counts the time its object stood on the stack. An answer that plays nothing (a pass, no attack, no block; `lets_go`) waits as a seat that cannot act does: a draw between 250 and 700 ms (`letting_go`), and a play at a window comes no sooner than that draw, so a bot's pass tells neither that it could act nor that it could not. It rejoins a second after a drop, and a dead bot task restarts with a fresh brain.
- A bot above Easy holds a kept stop at the end step of the others (`END_STEP_STOP`). It thinks at the one before its own turn and answers a pass there without the delay, so nobody sees a pause; a play waits the delay.
- `BotBrain` answers with its level's `SeatBrain`, seeded from the game seed and seat. Levels above Easy fetch an engine copy (`GameHandle::table`) and think on a blocking thread in one of the server's thinking slots (`Thinkers`, `MTG_BOT_THINKERS`, half the cores) and their game's single slot (`Thinkers::for_game`). A bot that sees others waiting thinks with a smaller share of its budget (half with one waiting, never under a fifth). After `TURN_ANSWERS` (120) answers in a turn it only passes.
- A brain that panics or thinks past `THINK_DEADLINE` (5 s, the wait for a slot included) is replaced and the decision gets `pace::fallback`, else a pass; the search runs under a `clock::Stop` at the deadline, so a late search frees its slot at once. An answer refused as illegal or failed is followed by the fallback; a refused fallback concedes the seat. A bot never stalls a game.

| Level | How it plays |
|---|---|
| Easy | A land when it can, else a random legal answer |
| Normal (`Settings::NORMAL`) | Up to 40 simulations a decision on the table as it is |
| Hard (`Settings::HARD`) | Up to 160 in worlds whose hidden cards are redealt (`Engine::redeal`); searches combat through the next turn |
| Very Hard (`Settings::VERY_HARD`) | Adds an information-set tree search (`deep.rs`, `Deep::FULL`, up to 600 iterations or 2.5 s) for decisions that matter |

Without a clock (`Settings::untimed`) answers depend on the seed alone. A bot reads only `Seen` (shared zones, its hand, counts) and plays for its team.

### Replays

What a film is, its head, moments and playing on: [replays.md](replays.md). The server's part (`registry/replays.rs`, `films/`):

- `GET /api/games/{id}/replay?seat=N&page=P` (`Registry::replay`) answers a `finished` recorded game as one page of `Replay`, `GET /api/games/{id}/replay/head` (`Registry::replay_head`) its `ReplayHead`. Both need a session (401; 503 without accounts). A non-number is 400; an unknown or unfinished game, a missing seat or page, and a server without records are one 404.
- Any signed-in account gets any seat's steps as that seat saw them (`viewer`), never another seat's hidden cards. Without `seat` the steps are the asker's own seat's, else the first seat's; `seat=table` shows the table without any hand.
- `replay::cut` ends a step where a player gets priority after an event that is not bookkeeping, so every step shows a change.
- A page holds `PAGE_STEPS` (50) steps; one of an older format is brought up to today's as it is served (`film::page_of_today`).
- `GET /api/games/{id}/play-on` tells a player from which steps they may play the game on, `POST` opens the game (`registry/play_on.rs`). Refused: who held no seat and a game without a replay (404), a step past the offer (409 `not_from_here`). The host is the seat its player had, not seat 0 (`Registry::host_of`, `GameInfo.host`).

### Game browser endpoints

`lobbies.rs` puts the registry's calls on HTTP.

- The seat routes (`PUT .../seats/{n}/deck`, `leave`, `release`, `PATCH`, `DELETE`) need a credential: `Authorization: Bearer <token>` wins over the session cookie; with neither, 503 `accounts_unavailable` or 401 `unauthenticated`. Listing and joining are open; a session binds the seat it joins. A credential opening no seat, an unknown game and a malformed id are one 404.
- `release`, `PATCH` and `DELETE` are the host's (403 `forbidden`); a player gives a seat back with `leave`. After the start they answer 409 `started`.
- A join checks the body and name before the game or code. A signed-in visitor is named after the account unless `name` is sent; a guest needs 1 to 32 characters without control or invisible marks (400 `invalid_name`).
- An unknown id, an invite game reached by id and a wrong code are one byte-identical 404; a right code reaches any game, so a full or started one gets 409 `full` or `started`. That refusal names the started game, so the page can offer to watch it; an account that sits in the game is handed its seat back, started or not.
- `POST /api/join/look` answers the row of `GET /api/lobbies` of the game a code names, listed or not, in its lobby or running, so the page of a link says who invites, how full it is and that it began before it asks for a name. It takes no seat; a wrong code and a game that is over are the 404 of `POST /api/join`, and its misses count with those.
- `POST /api/join` counts wrong codes per address (5 a minute, then 429 even for a right code). `GET /api/lobbies` counts every request, 304s too (`AttemptLimits::lobby_requests_per_ip`, 240 a minute: a Play page asks every 5 s, and a household shares an address); precon endpoints count apart (`precon_requests_per_ip`, 60).
- The lobby list has a strong `ETag` over its rows. 503 `lobbies_unavailable` means shutting down.

### Choosing a deck

The holder of a seat chooses its deck while the game is in its lobby (`seat_deck.rs`, `deck_choice.rs`, `lobbies.rs`). Legality only warns: which rules are checked and who reads the issues is in [deck-check.md](deck-check.md), The engine's check.

- A choice is a snapshot (`ChosenDeck`): engine cards, commanders, companion, `DeckRef`, `DeckFingerprint` and the table's view (`SeatDeck`); later deck edits change nothing. A card marked by hand plays as its printed side (`mtg_cards::assemble_by_hand`), named in `DeckRef::Oracle.by_hand`.
- The companion is the one card of the companion zone with a companion ability; it is revealed only at the opening and counts in `manual_cards`.
- The Attraction and Contraption decks are the zones of that name, an Attraction with its printing's lights, else the newest paper printing's. Both are in `DeckRef::Oracle` and the fingerprint. The `stickers` zone reaches no game.
- A deck id is a demo id, `precon:<code>` (no account needed) or a stored deck's UUID under the request's session; another account's or a missing deck is 404 `unknown_deck` (400 at creation).
- A random deck (`random_deck.rs`): `random:precon`, `random:mine` or `random:mine:<group id>` draws uniformly among those that suit the table, else among all, seeded by game and seat (`seed_for`). The drawn deck is an ordinary `ChosenDeck`; the lobby shows only "Random precon" or "Random deck" (`ChosenDeck::hidden_as`) and the start sends `DecksRevealed` before the opening batch. A join names no random deck. A Delves hero's draw is stored by its real id.
- `ChosenDeck::for_table` counts the table's issues into `SeatDeck.warnings` and moves commanders into the library at a Normal table. The setup skips the engine's deck check (`GameSetup::validate_decks` off). The one refusal is 422 `deck_blocked` for a deck with no card the database knows; unknown cards are left out.
- `PUT /api/games/{id}/seats/{n}/deck` is for the seat's holder; a ready seat gets 409 `seat_ready`, a running game 409 `started`. A seat made without a deck cannot be ready until its holder chooses; a seat given back returns to its original deck or none.
- When the game starts with decks other than the recipe's, the actor stores the new recipe and `games.manual_play` (`GameRecords::set_start`) before the first event; on failure the start is refused with `Internal` and the next `Ready` retries. `GameStatus::manual_play` is whether a held seat plays a deck with `manual_cards` above zero.

## Tournaments

`tournaments.rs` runs an organiser's rounds of Commander games between signed-in players; `tournaments/pairing.rs` pairs and ranks, `tournaments/store.rs` keeps the tables.

- Every route needs a session (503 `accounts_unavailable`, 401 `unauthenticated`). A tournament is seen by its organiser and players, 404 for anybody else; organiser routes answer a player 403. Organiser steps and drops run one at a time (`Tournaments::turn`).
- `POST /api/tournaments`: `commander_1v1` or `commander_2v2`, `swiss` or `elimination`, 1 to 15 Swiss rounds (default the base-2 log of the field, rounded up). The invite code it answers only signs an account up and stays visible to the organiser.
- Signing up (`POST .../invite/{code}/join`) is open while in `signup`: alone in 1v1, in 2v2 as a new team (`team_name`) or into `team`'s open place. One entrant per account (409 `already_joined`); a full team or a field of 64 is 409 `full`.
- `POST .../start` needs two complete entrants and shuffles them with the stored seed. Swiss pairs each entrant in standing order with the highest-ranked one it has not met (exhaustive search; a rematch only when unavoidable) and gives an odd field's bye to the lowest-ranked entrant without one. Elimination pairs neighbours in bracket order.
- Each match is a Commander game from `Registry::create_decked`: invite only, decks chosen in the lobby, seats alternating between entrants (A1, B1, A2, B2) and bound to their accounts (`GameOptions::accounts`), no player host, `take_backs: false` (`match_rules`). A 2v2 match is one Team Commander game (`HouseRules::teams`). A game dropped without a result is made again when the tournament is read; `POST .../games` makes missing ones.
- A match's result is read from its game record. `PUT .../matches/{round}/{table}` sets the outcome and marks it `corrected`, which a game result never overwrites.
- `POST .../next` needs every match of the round decided (409 `undecided`), then pairs the next round or finishes. `POST .../drop` (own entrant) and `POST .../entrants/{n}/drop` (organiser) stop an entrant's pairings and give an undecided current match to its opponent; a running match game ends as a concession.
- Standings: 3 points for a win or bye, 1 for a draw; ties by opponents' match-win fraction, game-win fraction, opponents' game-win fraction, then sign-up order. Fractions are at least 1/3.
- Deleting the organiser's account deletes its tournaments; a player's account leaves its entrant (`ON DELETE CASCADE`). Match games outlive their tournament.

## Delves

`delves.rs` serves the co-op boss rush. Rules, run state and leaderboard: [delves.md](delves.md).

- A new run's host is its first hero; a member who joins again keeps their place.
- A run is its header (`delves`: code, host, theme, seed, Heat), its event log (`delve_events`) and `delve_members`. Each request folds the log, applies the action, lets bot allies answer and appends the new events; one request at a time changes runs.
- The leaderboard (`delves/board.rs`) refolds only the runs whose `updated_at` changed (`DelveStore::started`, `DelveStore::events_of`); folds are kept in memory per run.
- `GET /ws/delves/{id}` (`delves/live.rs`) follows a run: the first frame is the `DelveView`, and every saved change sends each socket the run as its user sees it.
- A boss fight is a recorded game from `create_decked`: the heroes' decks (with the run's cards in place of basic lands), the boss's deck, the players' seats bound to their accounts, bots for the allies and the boss, and the `FightPlan` in `GameOptions.campaign` and the recipe. `make_fight` lays the run's `Timers` over every fight's house rules.
- A fight's end settles its run at once (`delves/ended.rs`): the recorder sends each ended game on the registry's `ended_games` channel and the settler folds it into the run under the run lock. A read of the run settles the same way, whichever comes first (the result from the record, each hero's end life and Spirit state from its log).
- A fight whose game expired is lost (`RunEvent::FightForfeited`); one an admin ended, that failed or that is gone is voided (`RunEvent::FightVoided`). Either way the fight is made again. Retreat (host only) ends the fight's table as an admin end and counts as forfeited.
- `MTG_TEST_HOOKS=1` serves `POST /api/test/delves/{id}/boss-concedes` for browser tests.

## Cards and decks

`Server::open_with(config, pool, cards)` takes the `CardSource` (database, rules, `Caps`) shared by games, card endpoints and deck checks. Rules are the embedded files plus the `card_rules` rows of `mtg-cli compile` ([data-sources.md](data-sources.md), mtg-cli): a file wins over a row, an unreadable row is logged and skipped, a changed row rebuilds the library. A request judges under one snapshot. Without a database: 503 `cards_unavailable`, `decks_unavailable`.

### Cards

Public and read-only (`card_api.rs`). `GET /api/cards` searches deck cards (never tokens or emblems); `GET /api/cards/{oracle_id}` returns one card with legality, printings, rulings and `reasons` (the clauses the game cannot run). The id is case-insensitive; malformed and unknown are one 404.

- `q` matches the name (contains, accents and case ignored) or the rules text in web-search syntax; `format` takes legal and restricted cards; `cmc` reads `3`, `2-4` or `5+`; `per_page` is 40 by default, at most 100. Blank values are no filter; an unknown parameter or malformed value is 400 `invalid_request`.
- A `q` that finds nothing is answered with up to three `suggestions`: near names that find a card under the other parameters.
- With `q` the order is by relevance, then name; ties break by oracle id, so pages never overlap.

### Pictures

`images.rs` and `images/` serve a card's picture from a disk cache filled from the Scryfall CDN on demand; public, 503 `cards_unavailable` without a database. Pictures are served as Scryfall serves them, never cropped, re-encoded, resized or marked.

- `GET /api/images/oracle/{oracle_id}/{face}/{size}` is the newest paper printing with a picture (else digital); `/printing/{printing_id}/{face}/{size}` one printing; `/token/{face}/{size}?name=&type=&colors=&power=&toughness=` a token by name, matched by the most shared facts with deterministic ties, so a URL always gives the same picture.
- `face` counts from 0; a one-picture printing answers it for every face. `size` is `small`, `normal`, `large`, `art_crop` or `png`; others are 400.
- 200 carries `Cache-Control: public, max-age=31536000, immutable` for a printing and `max-age=604800` for a card or token, and a strong `ETag` of the cache key; `If-None-Match` answers 304 without the cache or CDN. Missing pictures are one 404 `no_image` (the web draws a text face); a CDN failure is 502 `image_unavailable`.
- The stored link is checked: `https`, a host under `scryfall.io`, no port or credentials, a `.jpg` or `.png` path; a failing link is a missing picture.
- Cache: one file per picture in `MTG_IMAGE_CACHE`, written to a temporary name and renamed; least recently used files go once the total passes `MTG_IMAGE_CACHE_MIB`.
- Upstream: one fetch per link at a time; `User-Agent: mtg-cli/<version>`, no redirects, 30 s timeout; at most 8 in flight server-wide, starts 25 ms apart. After a timeout, 408, 425, 429 or 5xx it is tried again, three tries in all (waits of 2 s and 4 s, or `Retry-After` up to 20 s). Only a JPEG or PNG of at most 8 MiB is kept.
- Warm-up: a game's start fetches the `normal` picture of every face its seats play, four at a time (half the upstream slots), so a picture a player waits for never queues behind it; failures are only logged.

### Decks

`decks.rs`, `deck_cards.rs`, `deck_import.rs`. Every route needs an account (503 `decks_unavailable`, 401); another account's deck is 404. Bodies are at most 64 KiB (640 KiB for an import). `decks` and `deck_cards` belong to `mtg-db` (`DeckRepo`). The check itself, its report and what a save stores: [deck-check.md](deck-check.md).

- A save is refused with 400 `invalid_deck` (name outside 1 to 100 characters, notes over 10 000, a format outside `SUPPORTED_FORMATS`, over 250 lines or cards, a count outside 1 to 999, a bad id or printing) or 400 `unknown_cards`. An account stores at most 100 decks (409 `deck_limit`). `PUT /api/decks/{id}` replaces everything in one transaction.
- `GET /api/decks` checks every deck at request time in one load of their cards on the blocking pool; each card's support, draft state and differing clauses are decided once per library (`Library::read_differs`).
- A `by_hand` line (`deck_cards.by_hand`) makes its card `manual` (reason `OWNER_BY_HAND`, `deck_report_by_hand`); a card the engine cannot host stays `unplayable`.
- `POST /api/decks/check` takes `{deck}` (own deck or `precon:<code>`) or `{format, cards}`, and optionally `game` or `table` (`{format, house_rules?}`), not both; with a table, legality becomes a seat's verdict there (`judge_at_table`). It saves nothing.
- Import (`POST /api/decks/import`, nothing saved) reads a list in any `mtg-import` format (at most 100 000 characters and 1 000 lines) and answers `cards`, `unresolved` (with suggestions), `problems` and `ignored` ([data-sources.md](data-sources.md), Name resolution); a printing named as `(SET) 123` is kept when it belongs to the card.
- Export (`GET /api/decks/{id}/export?format=text|arena|mtgo`); a deck the format cannot hold is 422 `export_failed`.

### Art

`printings.rs`. The look of a printing comes from the Scryfall import; `GET /api/cards/{oracle_id}/printings` lists a card's printings newest first.

- `PUT /api/decks/{id}/printing` with `{zone, oracle_id, printing_id}` sets the art of the card's lines in that zone, or the default with `null`; 204, no check runs (art is no part of the deck hash).
- `GET /api/me/printings`, `PUT` and `DELETE /api/me/printings/{oracle_id}` keep the art an account plays a card in where a line chooses none (`preferred_printings`). Games carry each card's printing in `CardIdentity`, so every seat sees the owner's art.

### Precons

`precon_api.rs`, `precons.rs`. Public and read-only; every request counts per address (`AttemptLimits::precon_requests_per_ip`), also a check of a precon, which needs no session. `GET /api/precons` lists every precon, newest first; `GET /api/precons/{code}` returns one with issues and cards by board.

- A code is the set code and the name's slug (`c18-adaptive-enchantment`, at most 80 characters); a clash ends in the deck's id.
- `Judge::judge` judges a precon for list, view and seat alike ([deck-check.md](deck-check.md), Decisions).
- All judgements live in `CardSource::precon_index`, rebuilt when `PreconRepo::version`, `CardRepo::index_version`, `CardRulesRepo::version` or `DraftRepo::version` changes (Judging). A build is kept in `precon_judgements` under a fingerprint of those versions, the server build and the engine's capabilities: a start with a current row judges nothing, else serves it as the previous index.
- A request during a build waits at most `FRESH_WAIT` (500 ms) while an older index is held and then gets that one with `judging: true`; without one it waits for the build.
- A precon's page is built once per stamp of the index (the same four versions) and kept as its JSON for the whole process (`precons/pages.rs`); requests for it at once share one build. A page request under new rules or drafts takes its code from the held index of the same precons without waiting `FRESH_WAIT`.
- A seat plays a precon by `deck: "precon:<code>"` like a stored deck; refusals are 422 `deck_blocked` and 404 `unknown_deck`. One-click play is a create with it as seat 0's deck.

### Favourite precons

`favourites.rs`: `PUT` and `DELETE /api/favourites/precons/{code}` (account needed; idempotent 204; 404 `not_found`; `AttemptLimits::favourite_writes_per_user`). `PreconListItem.pictures` and `DeckListItem.pictures` are a deck's commanders, else its first card.

### Favourite GIFs

`favourite_gifs.rs` and `FavouriteGifRepo` ([chat.md](chat.md), Favourites and the last used): `GET` and `PUT /api/favourites/gifs` (the body is a `FavouriteGif`), `DELETE /api/favourites/gifs/{id}` (account needed; idempotent 204; changes count against `AttemptLimits::favourite_writes_per_user`). Only a GIF `talk/gif.rs` takes is kept, at most `MAX_FAVOURITE_GIFS` (200). Errors: 400 `invalid_request`, 409 `gif_limit`.

### Deck groups

`deck_groups.rs` and `DeckGroupRepo`: an account sorts its decks into named groups (at most `MAX_DECK_GROUPS_PER_USER` (50), names of 1 to 60 characters), each collapsed or open. A deck sits in any number of groups; deleting a group or deck removes only its memberships. `PUT /api/deck-groups/order` takes every id once. Errors: 404 `not_found`, 409 `group_limit`.

### Account preferences

`prefs.rs` and `PrefsRepo` keep a player's table settings (`UserPrefs`) across browsers: stops, "End my turn by hand", the always-yield list, auto choices, hand sort and Full Control held. Unsaved stops default to the own declare attackers and postcombat main (`default_stops`); a saved empty list stays empty. `PUT /api/me/prefs` takes at most `MAX_DEFAULT_STOPS` stops, one per side and step, and `MAX_AUTO_YIELDS` yields; bodies at most 8 KiB.

### Player statistics

`stats.rs` and `stats/` answer `GET /api/stats/*`. Answers, definitions and who sees whom: [player-stats.md](player-stats.md), Facts. `game_facts` and `seat_facts` hold what `mtg-stats` counts in a finished game, with the version of the definitions; both are derived and can be dropped at any time.

- The writer (`stats/writer.rs`) hears of each ended game as the Delves settler does, so the table never waits for it. `Registry::count_game` reads the recipe and the raw log, and builds the table and folds on a blocking thread; stored games are only read.
- Older games, and all of them after `FACTS_VERSION` changed, are counted newest first, one at a time: a pause of 200 ms between two while nobody plays, 30 s while somebody does, 1 min after a database error. A game that cannot be counted keeps its reason in `game_facts.failure`, is awaited by nobody and is tried again at the next start.
- A deck that changed since the game is no hindrance: the count ignores the recipe's fingerprints.
- Facts read once stay in memory (at most 5,000 games); who sat where, usernames and the sharing switch (`users.show_stats`) are read for every request, so a switch or a removed account counts at once.
- 401 without a session, 429 past `AttemptLimits::stats_requests_per_user`, 503 without a database.

### Feedback

The rules, limits and views: [feedback.md](feedback.md). `feedback.rs` holds the routes (`/api/feedback*` for a writer, `/api/admin/feedback*` for an admin), `feedback/text.rs` the cleaning, `feedback/marks.rs` "Look closer", `feedback/store.rs` the `FeedbackRepo`; the bodies are in `mtg_protocol::rest::feedback`.

- Every text passes one pure function: one line of plain text in NFC, at most 3 combining marks on a letter, without control, zero-width, direction, tag and private-use characters; the length counts characters after it. A run of 32 or more hex digits, blanks aside, is refused as a key (`holds_key`).
- Pieces are counted against the limits under one advisory lock. Requests count per account (`AttemptLimits::feedback_requests_per_user`).
- The view `feedback_new` is empty unless `feedback_review` says `friends`; the server writes that row from `FEEDBACK_REVIEW` at start (`public` until then).

### Fix marks

`fix_marks.rs` and `FixMarkRepo` (`card_fix_marks`): a player marks a card the game does not run whole, or one that misbehaves, as important to fix. Signed-in only; bodies at most 4 KiB.

- One row per account and card; a second `PUT` replaces the note and keeps the time. At most `MAX_FIX_MARKS_PER_USER` (500) per account (409 `fix_mark_limit`; a note on a marked card is always taken), under an advisory lock (`FixMarkRepo::mark_within`). Writes count per account (`AttemptLimits::fix_mark_writes_per_user`).
- An account reports at most `MAX_FIX_MARKS_PER_DAY` (30) different cards in 24 hours, marks and "Reads wrong" together (429 `fix_mark_day_limit`); an admin has no such limit.
- `PUT /api/fix-marks/{oracle_id}` on a card that plays on a draft (`read`, `forge`, `unverified` or proved `partial`) also appends the account's `wrong` verdict (Reads), so the card plays by hand from the next game.
- `GET /api/admin/card-marks` lists what each account's marks do, the most cards stopped first; `DELETE /api/admin/card-marks/{account}` takes back all its marks and `wrong` verdicts in one transaction (`FixMarkRepo::take_back_all`), so a card nobody else reports plays as it did before. Its `correct` verdicts stay.
- A note has at most `MAX_FIX_NOTE_CHARS` (280) characters and no control character but a line break.
- No player endpoint shows another account's mark. `FixMarkRepo::ranked(limit)` counts accounts per card; `mtg-cli fix-marks` prints it and `check-rules --gaps --marks` weighs gaps by marks.

### Card support

`card_support.rs` and `CardFeedRepo` (`card_refresh_runs`, `coverage_snapshots`); signed-in only. `mtg-cli refresh` and `mtg-cli coverage --all --snapshot` write the rows ([data-sources.md](data-sources.md), mtg-cli); only the newest two snapshots keep their missing cards.

- The page gets the newest snapshot, the trend over the newest `MAX_SUPPORT_HISTORY` (120), the newest refresh run and a feed of at most `MAX_FEED_EVENTS` (40), each naming at most `MAX_FEED_NAMES` (30) cards.
- The feed: a refresh run gives `new_precons` and `new_cards`, or `check_failed`; a snapshot gives `now_automatic` when cards newly play automatically or its release changed.

### Reads

A draft is a stored reading of a card's Oracle text that runs when trusted ([cards-dsl.md](cards-dsl.md), Read tier). `DraftRepo` (`card_drafts`) and `ReadRepo` (`card_reads`) hold drafts and verdicts; `reads.rs` serves them and `mtg-cli reads` prints them.

- `card_drafts` is written only by `mtg-cli compile`; `DraftRepo::insert` makes a draft current and retires the card's other, which stays readable for games that pinned it.
- `card_reads` is append-only (only `ReadRepo::delete_all_of` and an admin's `FixMarkRepo::take_back_all` remove rows): an account's newest row on a hash is its verdict; `user_id` null is the server's own verdict, always `wrong`; a `wrong` always has a note.
- A trusted Forge draft (source `forge`, `oracle_matches`, not `differs`) runs as `forge` until a `wrong` counts; a `differs` draft is pending until a `correct` counts.
- `GET /api/reads?deck=<id>` or `?precon=<code>` lists what the account has left to read there (`ReadQueue`); with neither, every card whose draft awaits a first read, `?mine=true` those in its decks; most played first (`card_ranks`). `judging` counts the drafts still being judged (Judging).
- `GET /api/reads/{oracle_id}` gives the current draft; the sheets of the last 128 drafts opened are kept, so the answer to a verdict writes none.
- `PUT /api/reads/{oracle_id}` appends the verdict on the shown hash (409 `stale_read` if not current); a `wrong` needs a note and marks the card to fix.
- `PUT /api/reads/{oracle_id}/pass` is "Not sure": the account leaves the shown hash to another reader (`read_passes`; 204, 409 as above). It is no verdict: the draft waits on.
- `CardSource` rebuilds the library when `DraftRepo::version` changes, so a verdict reaches card endpoints, deck checks and the precon index at once and a game at its start; a rebuilt `Library` inherits the decisions on every card whose compiled row, draft and verdicts did not change (`Library::inherit_decisions`).
- An `AbilityLeftToTable` event ([engine.md](engine.md), Fail-soft resolution) appends the server's `wrong` on the pinned hash with the error as note.
- **Pinning.** The started recipe stores `reads`, the `read_hash` of each card played on a draft; resume and replay build those rows, so a verdict never changes a running game, only its label (`CardDefinition.unverified`, outside the fingerprint). A resume fails when a pinned row is gone or a card's text or compiled rules changed.
- **Conjured cards.** `CardSource::conjured_in` resolves each name a game's decks conjure and pins its reads; `GameRecipe.conjured` keeps their fingerprints and a resume fails with `ConjuredChanged` when one differs.

### Shares

`GET /api/reads/share` (`read_share.rs`, `ReadShare`) gives each account ten of the most played cards nobody has confirmed, a new share each Monday (UTC). It is worked out from what is stored and kept nowhere, so every device of an account sees the same.

- Readers are the accounts with a live session and those that read this week. `done` counts the cards an account gave a verdict on or passed this week, wherever it did; what it lacks to ten is its quota, and at ten the share is done.
- From the most played on, each waiting card goes to the reader with room it pulls most to (a digest of week, account and card), so no two shares hold one card while the cards go round; when they do not, a reader also gets the most played cards of others. Among cards of one rank those a reader's decks hold go first, to that reader.
- A verdict takes its card and one place of its reader's quota, so nobody else's cards move; a card confirmed from outside its share is replaced by one other. A passed card rests until the next Monday and then goes to anybody but who passed it. A reader who joins takes cards from the others' shares.
- `PUT /api/reads/share/away` keeps the week whose invitation the account put away (`share_away`), and `ReadShare.away` tells it to every device. A pass may carry a note of at most 280 characters (`PassBody.note`), which the next readers of the card get without a name (`ReadCard.puzzled`).
- While drafts are being judged (`judging` over 0) the share holds no cards, since half a list would be another share.

### Judging

`judging.rs`: what cards come to is worked out apart from requests, on at most a quarter of the cores (at least one) for the whole process, card by card (`on_judging_cores`). Costs: [performance.md](performance.md), Judging and Cards to read.

- A read-back (what rules say against the printed text, `mtg_cards::read_backs`) hangs on the rules, the printed card and the sources of `mtg-cards` and `mtg-core` (`READ_BACK_VERSION`, taken at build time). The table `read_backs` (`ReadBackRepo`) keeps each under a digest of those, so a row never goes stale; rows of other versions go after two days.
- `CardSource` loads the read-backs before it builds a library and while it judges, and writes what it read back every 5 s and at the end, 200 rows a statement. `mtg-cli coverage --all` (the job after a release) finds and adds read-backs in the same table.
- The drafts waiting for a read are judged by one run per state of the rules, drafts, verdicts and cards (`WaitingReads`), however many ask; a new state stops the run before it. A list waits at most `FRESH_WAIT` (500 ms), then answers with what is judged and `judging`, the number of drafts to come; the client reads it again every 5 s until that is 0.
- `CardSource::warm` at a start: the kept precon judgements, the library, the cards of the stored decks, the precon index unless the kept one is current, the waiting drafts.

### Bulk reads

`bulk_reads.rs`: `GET /api/reads/bulk` lists the pending `differs` drafts the account has not judged whose every differing clause matches under `mtg_cards::wording` ([cards-dsl.md](cards-dsl.md), Bulk reads), from the run of Judging, with `judging` as Reads. `PUT /api/reads/bulk` (1 to `MAX_BULK_APPROVALS` cards) appends one `correct` per card still a candidate on the named hash and answers `approved` and `stale`. Same session, budget and 503 rules as Reads.

## Pace of play

At each priority decision the actor asks the seat, passes for it at once or passes after a short wait. Every pass takes the path of the seat's own answer (`Running::answer`).

### Windows

`windows::verdict` returns `Ask`, `Pass` or `Dwell` from the step, active player, stack, the seat's stops, mode, yield and `can_act`; auto-pass off is the `Held` mode. A decision that is not priority is asked, unless one of the answers below is given for the seat. The first matching rule wins:

| # | Condition | Verdict |
|---|---|---|
| 1 | Full Control (`NextWindow`, `Held`) | Ask at every window |
| 2 | A running yield (a stop ends it, except in the step it was asked at and under `MyTurnThrough`) | Pass at once |
| 3 | A stop of the seat for this side and step, a by-hand window, or its own end step with "End my turn by hand" (which never ends a yield) | Ask |
| 4 | A default window and the seat can act, by more than a draw that waits (below) and, with the `Answerable` stack stops at its own object, by a response | Ask |
| 4a | The end step before its own turn, empty stack and hand, no extra turn pending, and a permanent of the seat can draw; whatever the hand when a permanent can fetch a land, look at the library or store mana on a land (`can_prepare`) | Ask |
| 5 | Any other default window | `Dwell`; pass at once in its own main phase with an empty stack |
| 6 | Smart stops on, no yield, and a permanent of the seat has an ability its timing allows (`smart_stops::can_answer_now`) | Ask when it can be paid now, else `Dwell` |
| 7 | Anything else | Pass at once |

- **Default windows**: both main phases on the seat's own turn, declare attackers and blockers on any turn, and any step with another seat's object on the stack. A seat's own turn includes its team's shared turn (`GameState::is_active`), for windows, stop sides, the `MyTurn` yield and the active clock.
- **Smart stops** (rule 6: `windows::smart`, `AutoChoices.smart_stops`, off by default) read the battlefield only, never the hand.
- **Idle stops** (`idle_stops.rs`, `AutoChoices.skip_idle`, off by default) change rules 2, 3 and 5 for a seat out of Full Control, where it holds no one-turn stop and no by-hand window:
  - The seat's own second main phase with an empty stack is passed at once while the turn is quiet: since the first main phase ended the log holds nothing but steps, priority, emptied pools and a combat in which nobody had an attack to choose (`Quiet`, followed by `Stops::left`). The log is public, so the pace says nothing of the hand; an event the list does not know ends the quiet.
  - Otherwise that phase asks a seat that can act and is `Dwell` for one that cannot, and a lasting stop anywhere else does the same.
  - "End turn" passes through a lasting stop at that phase.
- **A draw that waits** (`mtg_engine::draw_answers`): with another seat's object on the stack, a seat is not stopped when its every answer is an activated ability of its own permanent that only brings it cards (a draw, a scry, a surveil, a look at the top of its library, a search for a land that goes to the hand or comes tapped; for mana, `{T}`, its own sacrifice, life or counters beside `{T}`) and each of them can still be used once the top object has resolved. That is read from the object played out on a copy, and where a hidden card or a choice leaves its outcome open, from its rules: a scry, a draw, a discard or a search of its own controller, of whose cards only lands may reach the battlefield, takes nothing from anybody else (`own_affairs.rs`). A land that comes untapped, a search for any other card, and a land or a search that a rule of the seat's own permanents names (landfall) are asked. So is a card to cycle: it is worth most at the end of the turn before one's own, and a stop kept for it there would show the hand. An ability that would do nothing does not count as an answer: one of its own permanent, for mana and `{T}` alone (never a creature's own `{T}`), whose every effect destroys, puts counters on or gives keywords or power and toughness to each of a set that holds nothing now (Oran-Rief with no green creature that entered this turn; Steel Hellkite's X before it has damaged a player), and one whose only effect needs a number that is not reached (Spinerock Knoll before 7 damage).
- **An ability for combat alone** (`combat_answers.rs`) waits like a draw, outside combat (upkeep, draw step, main phases and end step): one of the seat's own permanent, for mana, `{T}` or tapping others, that only gives more power, first strike, double strike, trample, menace, haste or "can't be blocked" until end of turn. Its player is asked again in the combat, or at their own empty stack before it. The question stays when the top object does anything else to creatures with more power or with the keyword (it is played out both ways and the events compared), when its outcome is open for more than its controller's own cards, when a trigger could hear the activation, its target or the tap, when haste would let a creature use its own `{T}`, and when the source or the mana would be gone. A bonus to toughness always asks.
  - An ability by which a land of the seat stores mana waits like a draw: for mana and `{T}` alone it puts counters on the land, which is no creature, that another ability of the land takes off for mana (Crucible of the Spirit Dragon, Fountain of Cho). Before the seat's own turn it is offered as a scry is (rule 4a). It asks where a rule of the seat's own permanents names counters, and where the land or its mana would be gone.
  - That is played out on a copy of the state as the stack forecast is. The seat is asked when one is lost (its source, its mana, its activation, the seat's game) and when public state does not decide the outcome (a question, a hidden zone, chance).
  - The attack of another seat's turn is judged alike, at its attackers and at its blockers with nothing on the stack: the damage is played out as the attackers stand (`forecast::after_combat`), and the seat is asked when that takes the draw or its game.
  - Rule 5 then hides it as it hides an empty hand; rule 4a reads the hand's size, the board and the mana, all public. In 24 seeded four-seat Commander games of Normal bots 68 of 623 stops at another's object (11%) are such draws, 16 more are asked for an open outcome.
  - What a seat loses that is not asked there: to dig for an answer to this very object with mana left to cast it, and to draw before it knows how the object resolves, in the cases where it has more mana now than at its next stop. A stop at the step, Full Control and "next window" ask it as ever.
- **Combat elsewhere**: a seat that nobody attacks, nor its team or what they control, is asked about the combat of another seat's turn once, at the blockers. At the attackers, with nothing on the stack, it waits as a seat that cannot act (`windows::attack_elsewhere`). A stop there asks as ever.
- **Priority by team** (`running/team.rs`, CR 805.5): while the priority holder is asked, each teammate who shares the team's priority and whom the windows ask is sent a priority decision beside it, with no clock (`Running::settle_team`). The teammate's answer keeps the holder's decision and clock. `Deciding` lists every teammate who shares the priority, asked or not, so it tells nobody who could act.
- **Team consults** (`tm1d_consult.rs`, CR 805.3a): `Consult { to, advice }` is checked by the engine and told as `Consulted` to the seats of that team only; a refusal is `Error{IllegalAnswer}` to the adviser. Never stored or logged.
- **A Spirit** (Delves) has its own default windows by the same function (`Window::is_default`, facts in `Haunt`): its team's upkeep and main phases with an empty stack, the boss side's beginning of combat and its declare attackers step when it attacks the Spirit's team, and any moment a boss-side object is on the stack. Party spells never ask it; every other step is passed. Rules 1 to 3 and 5 stand.

Answers the server gives for a seat out of Full Control:

- **One legal answer.** A question with one legal answer every seat can see (`mtg_engine::choose::sole_answer`) is answered, and a payment the seat cannot make (`YesNoOptions::only_no`) is declined. A question whose one answer could come from a hidden zone (`YesNoOptions::unseen`) is always asked.
- **A payment of nothing** is made when nothing was asked before it or the last answer was one target, one way or the optional costs (`Running::pays_nothing`). After several picks it is asked, since its Confirm is the only one of the cast. The tax of an attack or block is always asked.
- **A payment of an announced spell or ability that gives nothing up** is made at once (`Running::pays_without_loss`): one that can be made in one way only (`Engine::pays_one_way`), and one that leaves untapped whatever any other payment would leave (`Engine::best_payment`). Both read what every player sees, the sources and the cost, never the hand, since a payment that is asked takes time the others notice. Not made for a seat that has "Always show the payment" (`AutoChoices.show_payment`). It is taken back as every cast is.
- **"Pay for me when nothing I hold needs the mana"** (`AutoChoices.pay_settled`, off by default; `Running::pays_settled`): the proposed payment is made where no other leaves the seat more of what it holds (`Engine::payment_stakes`, `settled`). It reads the hand, so the payment waits out a [dwell](#dwell) first, held back like a pass, and the table hears the same after the same wait as for a seat that is asked. "Always show the payment" overrides it.
- **"Always pay for me"** (`AutoChoices.auto_pay`, `pace::auto_paid`): a `PayMana` is answered `Auto` whenever plain mana pays (`mana::plain_payment`: the pool and mana abilities that only add mana, hybrid and Phyrexian paid with mana, `{S}` with snow, X announced, no help used, no life paid); the engine's `Auto` makes that payment (`mana::propose`).
  - Otherwise `PayOptions.asked` says why; with `AutoChoices.auto_pay_all` (`pace::paid_anyway`) it is answered `Auto` anyway unless the life it takes reaches the payer's total.
  - The answer is a step in the run that cast the spell, so a take-back after it undoes cast and payment together.
- **A group of equal triggers** (`AnswerSame`, `running/same.rs`), in Full Control too: the answer is kept as a standing one. `auto_answer` gives it to each later member that asks the same (`SameQuestion::takes`), and the seat passes priority for a member on top of the stack while the others keep theirs. It ends with the group, with a member that asks anything else and with a cut of the log (a take-back).

### Stops, Full Control and yields

The messages and end rules are in [protocol.md](protocol.md), Pace of play. On the server:

- Stops and modes live in the actor per seat (`Stops`) and are never stored, so a resumed game starts every seat in the default mode. Setting one takes no engine step, so the pending decision keeps its id.
- A one-turn stop goes once the game has left its step. `NextWindow` returns to `Off` when the seat passes.
- **A by-hand window**: once a spell or ability resolves whose card has clauses owed at resolution (`ManualClause::owed_at_resolution`), the game leaves an ability to the table (`AbilityLeftToTable`) or a by-hand line comes due (`ByHandDue`), its seat holds a stop at every window until it passes; `ObjectView.manual_owed` flags those objects ([web.md](web.md), Manual menu).
- Full Control on ends a running yield and refuses `Yield`; turned off at a decision the windows pass for, it passes at once.
- `AutoChoices.skip_triggers` (`auto_yields::passes_for`) and `AutoChoices.stack_stops` (`stack_stops::passes_for`) pass by what is on top of the stack. Setting either at such a decision passes at once (`take_stops_passing`). Full Control and a by-hand window ask anyway.
- **A stop at one's own object** (`StackStops::Answerable`, off until a player picks it): with the seat's own spell or ability on top, `windows::verdict` takes a seat with no response for one that cannot act (`mtg_engine::own_answers::may_respond`), so rule 5 hides it behind the same dwell; `pace_leak.rs` compares tables that differ in the hidden hand alone. Stops, Full Control and a by-hand window ask as ever, and in doubt the seat is asked:
  - A response is a play whose rules name a spell or ability (counter, copy, new targets), or hold anything beyond the effects known to leave the stack alone: a rule, a replacement, a trigger that hears more than its own card, a clause to play by hand.
  - While the top object is not settled, every play is one that could not wait (`draw_answers::only_waits`). It is settled when nothing its controller does first changes it or what they keep: a permanent that only arrives, a token, cards drawn, fixed damage to another player. A sweeper, a count of the table, an untap, a discard, a sacrifice, harm to the seat's own and a second copy of a legend are not.
  - A settled object still minds an order given to the library it takes cards from, a sweeper before a permanent arrives, a keyword for the source of its damage, and a removal while another player's permanent has a rule or replacement that could change how it resolves.
- `AutoSkip` and `CancelAutoSkip` set a seat's rules for its own triggers (`auto_skips.rs`), never stored; `Running::auto_answer` applies them after the engine's sole answer and before `AutoChoices`, outside Full Control.
- Yields are never stored. Their end rules (`Active::ends_at`) read the table alone, never `can_act`. A yield that ends at once reissues the decision with a new id.
- "Resolve all" is the `Resolve` yield: it passes until the stack the seat saw has resolved. Questions on the way are sent and leave it running.

### Passes and saves

- An answer, its passes and the save are one unit (`publish_with`): copies of yields and stops, `Running::skip_idle` (the passes), one projection, one append, one batch per seat. The copies replace the seats' own only once saved, so a failed save restores engine, yields, stops and modes.
- A run of passes stops at the first decision the windows ask or that waits for a dwell, at any other decision, at the game's end and after `MAX_IDLE_PASSES` (500), where the decision is sent and the seat's yield ends with a notice. `start_up` settles a resumed game before any client connects.

### Take-backs

The messages are in [protocol.md](protocol.md), Take-backs; what may be taken back in [engine.md](engine.md), Take-backs.

- `take_backs.rs`: `TakeBack` asks the engine (`take_back_offer`); a second open request is `Error{BadMessage}`. Every other seat in the game has `TAKE_BACK_WAIT` (15 s) to vote; a decline or silence ends it. Bots agree at once. Tournament games refuse take-backs.
- The game goes on meanwhile; a step that changes the seat's offer ends the request as `Withdrawn`. Once all agreed, `Running::take_back` is a step, then `TakeBackEnded` `Approved`.
- After every step each connected seat gets `TakeBackOffer` when its offer changed, and on join or resync with the open request.
- A step that cuts the log (`Engine::cut_since`: a take-back, or a cast backed out of with its mana) is saved with `EventStore::rewind` (delete from the cut and append, one transaction) and announced as a `Snapshot` marked `rewound` to every seat and spectator. A failed save restores the engine and its cut events.

### Going back

- `go_backs.rs` notes each pass a seat sends itself and the seats server bots play (`GameHandle::mark_bot`). A seat's offer is the engine's `go_back_offer` restricted to its own sent passes, so it shows nothing of where another seat was asked.
- `GoBack` asks every person still in the game who passed since (`Engine::passed_since`, bots left out), who have `GO_BACK_WAIT` (15 s) to vote. A decline or silence ends it, as do the asker's `CancelGoBack` and a step that changes its offer (`Withdrawn`); a person who passes meanwhile is added. One request at a time; a stray vote is `Error{BadMessage}`.
- With no one to ask, or once all agreed, it ends the seat's yield, runs `Running::go_back` as a log-cutting step (saved and announced as for take-backs) and puts the seat in `NextWindow` when it was `Off`, so it is asked at its pass again.
- After every step each seat gets `GoBackOffer` when its offer changed, and on join or resync.

### Manual actions

- `ClientMessage::Manual {action}` is accepted at any time from a seat in the game (`running/manual.rs`) and lands between engine decisions. A seat that lost or a finished game gets `Error{BadMessage}`, a refused action `Error{IllegalAnswer}` with the reason.
- The step is `Engine::manual`, published like a concession. While a replacement question holds a batch the action waits in `Running.deferred` and applies once the engine is settled.
- A decision left equal keeps its id and clock; a changed one is resent under a new id. A decision of the same seat and kind keeps its clock (`carried_clock`), so a manual action never starts, resets or extends a clock.
- After a step back (`Answer::Back`, in an announcement or among the piles a player makes) the clock runs on (`stepped_clock`): a question asked before gets what is left, and only a question further on than any before starts a clock of its own.

### Response clocks

- A decision gets its clock when issued (`Running::settle`, `Pace::clock_for`) from its kind and seat alone, so a `Priority` decision is clocked whether the seat can act or not. The match names every kind: a new kind must choose its clock and fallback.
- The `timers` house rule picks the set in every mode; `Pace::clocks(timers)` gives a table's lengths, `RuleSet::timers` holds the choice. A `MTG_*_SECS` setting changes `Relaxed` and `Quick` alike (`Pace::set_clocks`), never `Off`; `0` is no clock.

| Clock | Runs for | `Relaxed` (default) | `Quick` | Setting |
|---|---|---|---|---|
| Response | A non-active seat's quick answers, priority included (`Class::of`) | 30 s | 10 s | `MTG_RESPONSE_SECS` |
| Blocks | Declaring blockers, only with the `blocker_timer` house rule | 90 s | 45 s | `MTG_BLOCK_SECS` |
| Think | A non-active seat paying, dividing damage, attacking or discarding | 3 min | 1 min | `MTG_THINK_SECS` |
| Active | Every decision of the active player's turn | none | none | `MTG_ACTIVE_SECS` |
| Extension | What the bank adds | 60 s | 20 s | `MTG_EXTENSION_SECS` |

- `Off` has no clock and no extension. The opening (mulligans, bottoming, its scry) has no clock (`Pace::OPENING_CLOCK`). The dwell and the idle close are not clocks and stay under every setting.
- The countdown shows after `MTG_CLOCK_GRACE_SECS`; `Decision.show_after_ms` ([protocol.md](protocol.md), Decisions) is absent when it shows at once. A reconnect is told what is left.
- **Timer bank** (`bank.rs`): three own turns in a row without a reached deadline earn an extension, at most three (`BANK_TURNS`, `BANK_MAX`); a reached deadline restarts the count. At a deadline the seat spends one (`Running::extend`): the deadline moves, the decision is resent with its id, every seat gets `Bank`; only an empty bank lets `fall_back` answer. The bank is public (`PlayerView.bank`) and in memory, so a resume starts it empty.
- **Turn time** (`turn_time.rs`): each seat's wall time on its own turns, chess-clock style; the opening is no turn and time with nobody connected does not count. Under shared team turns a seat's count runs only while the game waits on that seat. `Running::watch_times` charges after every engine change; the actor stamps `PlayerView.turn_time_ms` and `turn_time_running` at send time. In memory; a resume starts from zero.
- The clock ignores the mode, runs while the seat is away ([A seat that is away](#a-seat-that-is-away)), stops with any answer and restarts on resume.
- What came first is done first (`table.rs`, `next_task`): a command carries when it was sent, and one sent once a clock had run out waits until that clock is dealt with, also when the table was busy at the deadline.
- **At the deadline** `Running::fall_back` answers through `Running::answer`, all questions of a run asked as one together (`Answer::AsOne`), and logs `clock ran out; the table answered for the seat` with game, seat and kind, never a card. A late answer is `StaleDecision`. A failed save retries a second later; a decision with no answer stops its clock and waits; a refused fallback concedes the seat.
- The fallback decides least and shows nothing, from kind and options alone (`pace.rs` tables every kind): a pass; the first cards, option or mode; the lowest number; `Cancel` where a cast is free to take back; only the required attackers and blockers; lethal damage in order; no target; no optional cost; an even division; "No".

### Dwell

- A seat that cannot act at a default window and holds no stop, Full Control or yield is neither asked nor passed at once, since an instant pass would show it holds nothing.
- The decision is held back (`Running::settle`): never sent, an answer for it is stale. At its `due` time `expire` passes through `fall_back` in a step of its own, so other seats see a seat that could act and passed.
- The wait is uniform in 250 to 700 ms (`MTG_DWELL_MS`), drawn per seat from an OS-seeded generator independent of the game. It is wall clock only: log, event order and state hash equal those without dwell. `Dwell::OFF` (also `Pace::MANUAL`) passes at once.
- A stop, Full Control or auto-pass off sends the decision at once; a yield passes at once; a concession ends the wait.
- It hides whether a seat could act in a combat window or with a spell on the stack. It hides its own main phase with an empty stack only while it is away. It does not hide how long an acting seat takes, or its choice of stops and yields.

### Waiting side by side

Once the first seat of a round of priority has passed, every seat after it starts at the same moment (`running/ahead.rs`): one that cannot act starts its dwell, one the table would ask is asked **ahead** of its turn. The passes still take effect in turn order, each as soon as the seat is ready and holds priority.

**The rule that hides.** Let the round open at `s` and seat `k` be ready `y(k)` later: a drawn dwell for a seat that cannot act, the time its player takes for one that is asked. The table sees seat `k` pass at the later of `s + y(k)` and the pass before it. Whether the seat was asked enters this only through `y(k)`, which is what one dwell alone hides already: the wait is as long as a person or a bot takes to let something go. So nothing new is told about any seat, in any order, for any number of seats, whoever is a bot and whoever is in Full Control (a seat that is asked at every window, and so asked ahead).

**Why the seats that can act are asked ahead too.** Idle waits cannot be shared while the others are asked one after another:

- A seat that passed and was followed at once by the end of the round would know that nobody after it could act, so a seat that is asked in turn needs a whole wait behind it; the seats before it need one as well, or its question comes too soon.
- A round in which one seat of three acts then takes two waits and that seat's time. A round in which none can act has to take as long, or its shortness says so: three waits, as one after another. Hiding the single passes, or drawing one wait for a run of idle seats, moves the tell to the length of the round.

**What is told to whom.**

- A question asked ahead is known to its seat alone: `Deciding`, `Presence`, the clocks, the turn time and the priority of the view name the holder only. Its clock starts when the seat holds priority.
- An answer given ahead is held and nobody is told. A held pass and a dwell that is over are one case (`Running::judge`): both pass in the batch of the pass that hands them priority. A held play is made as a step of its own as soon as the seat holds priority.
- A pass given ahead can be taken back until it takes effect (`TakeBackPass`, `Running::release_pass`): the seat is told that it is held (`PassHeld`) and is asked again. The seats before it hold priority still, so nothing has come of the pass and nobody else hears of it.
- Anything but a pass ends the round: the questions asked ahead are withdrawn (`Withdrawn`), the answers held are dropped, and the next round draws and asks anew. A step that keeps the pending decision (a concession, a manual action) keeps those that did not change.
- A wait is drawn for a seat whether it is asked or not, from a stream of its own, so no draw depends on what another seat could do.
- Teammates who share their team's priority (CR 805.5) are asked, or wait, with the first of them. A play of theirs is made at once, whoever of the team holds priority; a pass is held like any other, because a teammate who passes before the holder could act.

**What stays one after another.** The first seat of a round (with a shared turn, the first team), so nobody is asked about a stack its caster still adds to and a duel has the pace it had; a seat whose answers another player gives; and every seat while the dwell is off. A yield still passes at once: that is its player's choice, and a seat that yields may hold anything.

### A seat that is away

While a seat's client is gone (`running/away.rs`), the table waits for it the same whether it could act or not:

- Priority on a clock is waited out as if it were asked: `Deciding`, `Presence` and the clock are those of a question, though a seat that cannot act has none. Its pass follows when the clock ends. An extension of its bank is not spent on it.
- Once a clock has run out on it, the table waits for it no more: each of its windows on a clock takes one dwell, able or not, until its player is back.
- Its player is asked at the window that is open on return wherever the rules above ask.
- Without a dwell (`MTG_DWELL_MS=0`) nothing hides who can act, for a seat that is away as for any other.
- In its own turn the game stands until its player is back, at every default window and in its open main phase, able or not and with any clock: a pass would tell that it can do nothing. Only a yield it gave passes for it. Back again, it is asked where it could act, and a window it could not act in takes one dwell.
- With `timers: Off` a seat that can act in another's turn is waited for as ever: the game stands until its player answers.

### Choice times

- `choice_times.rs` counts how long people take over their choices, so that two releases of the table can be compared on real play. Only sums are kept (`choice_times`, `flow_times`), by release, day (UTC), kind of choice, device class and time bucket. No player, game, card, address or exact time is stored or logged, and Settings says so in one sentence.
- A choice runs from the moment its seat is asked until its answer reaches the actor. It counts once the game has taken and saved the answer. Not counted: answers of bots, passes and answers the table gives (windows, yields, clocks), questions asked before the seat's newest connection, and games that are not recorded or were played on from a replay.
- A flow runs from the press on a spell or an ability that is no mana ability to its last answer. It ends `finished`, `cancelled` or `taken-back`; a finished one is counted once it can no longer be taken back. One that the clock or a lost connection ends counts nothing.
- The client says in `Join` whether it is a phone (the shorter side of the screen under 600 CSS pixels); without that the device is `unknown`.
- A move only adds to a map in memory (`ChoiceCounts`). One task writes the map in one statement once a minute, and `serve` once more at shutdown. A write that fails or takes over `WRITE_LIMIT` (5 s) loses its counts with a warning, and its connection leaves the pool.
- `mtg-cli choice-times` prints the last three releases side by side (`--last N`, `--release A,B`, `--device phone|larger`). Under 30 answers it prints the number and "too few".

## Previews

The actor answers `Preview` itself (`preview.rs`) from `Engine::preview_forecast`, null when there is none ([protocol.md](protocol.md), Preview). A per-seat bucket (`PREVIEW_BURST` 20, then `PREVIEWS_PER_SECOND` 10) lasts the game; over it the answer is null without touching the engine.

## Configuration

Blank values count as unset; any other malformed value refuses to start (`ConfigError`). `ServerConfig` holds more values (queues, socket limits, retention, hash cost) that only tests set.

| Variable | Default | Meaning |
|---|---|---|
| `MTG_BIND` | `127.0.0.1:8080` | Listen address. |
| `MTG_ALLOWED_ORIGINS` | none | Comma list of `http(s)://host[:port]` origins besides the server's own host. |
| `MTG_MAX_GAMES` | 100 | Most games alive at once. |
| `MTG_BOT_THINKERS` | half the cores | Bots searching at once; one per game. |
| `MTG_GAME_THREADS` | the cores, at least 2 | Games computing at once (Game work). |
| `MTG_MOVE_LIMIT_SECS` | 15 | Computing time after which a move is given up; 2 to 600. |
| `MTG_IDLE_CLOSE_SECS` | 3600 | A started game with no person at a seat and no answer closes as `expired`; 60 to 604 800. |
| `MTG_BOTS_ALONE_SECS` | 900 | A game with bot seats and no person connected closes as `expired`; 60 to 604 800. |
| `MTG_PRACTICE_ALONE_SECS` | 180 | A practice game with no learner connected closes; 60 to 604 800. |
| `MTG_AUTO_PASS` | on | `1`/`on`/`true` or `0`/`off`/`false`; off starts every seat in `Held`. |
| `MTG_RESPONSE_SECS` | 30 relaxed, 10 quick | Response clock (Response clocks); `0` for none, at most 86 400. |
| `MTG_BLOCK_SECS` | 90 relaxed, 45 quick | Blockers clock where `blocker_timer` is on; same range. |
| `MTG_THINK_SECS` | 180 relaxed, 60 quick | Think clock; same range. |
| `MTG_ACTIVE_SECS` | 0 | Every decision of the active player's turn after the opening; same range. |
| `MTG_EXTENSION_SECS` | 60 relaxed, 20 quick | Seconds a bank extension adds; `0` turns the bank off. |
| `MTG_CLOCK_GRACE_SECS` | 3 | Seconds before a countdown shows; at most 86 400. |
| `MTG_DWELL_MS` | `250-700` | Dwell range, one number for a fixed wait, `0` for none; at most 5000. |
| `MTG_TUTORIAL_BEAT_MS` | 700 | The practice bot's wait before each answer; 0 to 5000. |
| `MTG_RELEASE` | `dev` | The release the choice times are kept by; the server image sets its tag. |
| `MTG_REGISTRATION` | `open` | `closed` refuses self-registration. |
| `MTG_ADMIN_USERNAMES` | unset | The admins' usernames, comma-separated (Admin). |
| `MTG_ADMIN_USERNAME` | unset | One more admin username. |
| `FEEDBACK_REVIEW` | `friends` | `public` keeps every new piece of feedback from the view `feedback_new` (Feedback). |
| `MTG_COOKIE_SECURE` | 0 | `1` marks the session cookie `Secure`. |
| `MTG_TRUSTED_PROXIES` | 0 | Reverse proxies in front, 0 to 16. |
| `MTG_SEED` | random | A `u64` every game shuffles with; for tests and replays. |
| `MTG_REGISTER_PER_IP` | 10 | Registrations per address per 15 minutes, 1 to 100 000 (the e2e accounts server raises it). |
| `MTG_TEST_HOOKS` | off | `1` serves the browser-test hooks (Delves); never in production. |
| `DATABASE_URL` | unset | Postgres URL, never logged; unset keeps games in memory without accounts. `.cargo/config.toml` defaults it to the local database. |
| `MTG_IMAGE_CACHE` | `$XDG_CACHE_HOME/mtg-server/images` | Picture cache directory (else `~/.cache/mtg-server/images`). |
| `MTG_IMAGE_CACHE_MIB` | 2048 | Picture cache limit, 1 to 1 048 576. |
| `KLIPY_KEY` | unset | The key pages ask KLIPY for GIFs with; unset, there is no GIF button ([chat.md](chat.md), GIFs). |
| `RUST_LOG` | `info` | Log filter. |

## Testing

- Actor tests drive games through `GameHandle` with bot and manual clients (`tests/it/common`) and compare log, state hash and result with a bare engine; `tests/it/windows.rs` compares the actor with `mtg-testkit`'s `Windows` rule for 2 to 4 seats.
- Clocks, the dwell and the leak tests run on tokio's paused time. The leak tests (`pace_leak.rs`, `pay_leak.rs`) play two games differing in one fact and require identical messages to every other seat. `many_seat_pace.rs` runs clocks, the bank and hidden hands at 13, 32 and 64 seats.
- `game_work.rs` hangs a game before its work, in an engine step and after its save (`WorkLimits::probe`, a format whose rules wait) and holds the other game and `/healthz` to a bound; `pg_slow_resume.rs` does so at the boot.
- Transport tests (`tests/it/net`) use a real listener on port 0, raw TCP for hostile HTTP and tokio-tungstenite for sockets; `FlakyStore` fails writes on demand.
- Each HTTP area has a fake-registry test and a Postgres one (`pg_*.rs`), scanning answers for tokens, codes and card names that must not appear. Postgres tests use the check's throwaway database ([testing.md](testing.md)) and `#[sqlx::test(migrations = false)]` with `migrate`. The ignored `pg_commander_real.rs` needs a compiled database in `MTG_REAL_DATABASE_URL`.
