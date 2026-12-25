# Deployment

How the game runs on the k3s cluster and how a release reaches it.

## Parts

- `deploy/server.Dockerfile` builds `mtg-server` and `mtg-cli` into one Debian slim image (user 10001) that carries its tag as `MTG_RELEASE`; `deploy/web.Dockerfile` builds the client and serves it with nginx (`deploy/nginx.conf`: precompressed `.gz` twins, `/assets` cached for a year, every other path is the client). Both are `linux/amd64`.
- The Helm chart `apps/magic` of the `k3s-cluster-manifests` repo runs them in namespace `magic`, pinned to `queen`: a Postgres StatefulSet, the server (one replica, `Recreate`, an init container running `mtg-cli migrate`), the web, one Ingress on `magic.hivemindcloud.dk` (`/api`, `/ws`, `/healthz` to the server, the rest to the web), a post-sync Job running `mtg-cli compile --all` and then `mtg-cli coverage --all --snapshot`, and the CronJob `magic-ingest` (Card data). Secrets, DNS, backups and restore are in that repo's `docs/magic.md`.
- The server sits behind the nginx ingress: `MTG_TRUSTED_PROXIES=1`, `MTG_COOKIE_SECURE=1`, `MTG_ALLOWED_ORIGINS=https://<host>`. Chart values: `server.registration` sets `MTG_REGISTRATION`, `server.admins` sets `MTG_ADMIN_USERNAMES` (Accounts), `server.imageCacheMiB` sizes the picture volume. `MTG_SEED` stays unset. Every variable: [server.md](server.md), Configuration.
- Games live in memory with their event log in Postgres, so a restart resumes them; a release that changes a card's rules fails the stored games using it at the next boot, so releases go between games.

## Release

`scripts/release.sh [vX.Y.Z]` runs from a clean `main` equal to `origin/main`, on a machine that reaches the registry over Tailscale (`MTG_REGISTRY`):

1. builds both images with the persistent buildx builder `magic-release` and pushes `magic-server:<tag>` and `magic-web:<tag>`;
2. refuses while a game is running (`--even-if-games` overrides);
3. sets `tag:` in `apps/magic/values.yaml` of the manifests clone (`MTG_MANIFESTS`), commits and pushes;
4. tags the commit and pushes the tag;
5. asks ArgoCD to refresh and waits for both Deployments to roll out.

Without a tag it takes the next patch after the latest `vX.Y.Z`. A release refused by a running game leaves its images in the registry: once the game ends, `--rollback <tag>` rolls them out and the commit is tagged by hand. `--rollback vX.Y.Z` points the cluster at any tag the registry holds and builds nothing; migrations only move forward, so a rollback across a schema change needs a fix forward.

## Accounts

`MTG_ADMIN_USERNAMES` (chart `server.admins`, a list) names the accounts that make the others (`POST /api/admin/users`, the client's Accounts page); `MTG_ADMIN_USERNAME` (`server.admin`) adds one more. At every start the server marks the named accounts admin and clears every other, so a name taken off the list loses admin at the next start; a name without an account logs a warning and creates nothing. With `MTG_REGISTRATION=closed` nobody else registers.

A fresh install, or a recovery when `server.admins` names no account:

1. Set `server.registration` to `open` (and, for a recovery, add the new account's name to `server.admins`), roll out.
2. Register the owner's account through the client.
3. Set `server.admins` to that username and `server.registration` to `closed`, roll out, sign in: the account menu shows Accounts.

Do the steps without a pause: while registration is open anyone could take the name. No admin account can be deleted and no admin sets another admin's password; an admin who forgot theirs is taken off `server.admins`, rolled out, given a new password from another admin's Accounts page and added back.

## Card data

The CronJob `magic-ingest` runs `mtg-cli refresh` daily at 04:00 Europe/Copenhagen with its own cache volume (`magic-card-cache`, `MTG_CACHE_DIR=/cache`): it fetches Scryfall and MTGJSON, loads and compiles what changed, takes a coverage snapshot and records the run for the Card support page ([data-sources.md](data-sources.md)). A day without upstream change downloads only the listings. While a game runs it loads nothing and records the run as deferred. A refresh by hand: `kubectl -n magic create job --from=cronjob/magic-ingest ingest-$(date +%F)`; `mtg-cli refresh --force` loads even when nothing changed. Pictures load from the Scryfall CDN as games ask for them and stay in the picture volume.

## Operations

Read-only checks from a machine that reaches the cluster:

- State: `kubectl -n magic get deploy,pods`, `curl -s https://magic.hivemindcloud.dk/healthz`, logs with `kubectl -n magic logs deploy/magic-server -c server`. A move over 250 ms logs a `slow move` warning with the time of each stage (target `mtg_server::moves`; `docs/performance.md`, Profile).
- `/healthz` body: `ok`; `ok (N slow, M given up)` while games compute for long and the rest plays on (look for `a game's work was given up` in the log, which names the game); 503 `stuck: …` when slow moves hold every game thread ([server.md](server.md), Game work).
- Probes for the chart, all `GET /healthz` on the server: `startupProbe` `periodSeconds: 10`, `timeoutSeconds: 5`, `failureThreshold: 90` (the route answers once the cards and stored games are loaded, up to 15 minutes); `livenessProbe` `periodSeconds: 15`, `timeoutSeconds: 5`, `failureThreshold: 8` (a restart after 2 minutes, eight times the move limit, so no single slow move causes one); `readinessProbe` `periodSeconds: 10`, `timeoutSeconds: 5`, `failureThreshold: 3`. A restart loses no saved move: every game resumes from its log.
- Cards marked to fix: `kubectl -n magic exec deploy/magic-server -c server -- mtg-cli fix-marks --limit 30`.
- Failed games (each an engine or server bug to reproduce): `kubectl -n magic exec magic-db-0 -- psql -U magic -d magic -Atc "select id, failure_reason, failure from games where status = 'failed' order by created_at desc limit 10"`.
- Backups: a nightly CronJob dumps the database to its own volume on queen and keeps the newest 14; copy a dump off the machine from time to time.
- Films of finished games (`game_films`, `game_film_pages`; [replays.md](replays.md)) add about 0.25 MB a game to the database and to every dump (half the games under 0.12 MB, the longest known 2.4 MB): a quarter to a third of what the game's log takes. They are compressed already, so a dump does not shrink them.
- How many films there are, by source, and the finished games that have none yet: `kubectl -n magic exec magic-db-0 -- psql -U magic -d magic -c "select coalesce(f.source, 'not filmed yet') as source, count(*) as games, count(*) filter (where f.steps = 0) as nothing_folds, count(*) filter (where f.head ->> 'cut_short' is not null) as cut_short from games g left join game_films f on f.game_id = g.id where g.status = 'finished' group by 1 order by 1"`. `game_films.detail` says for the operator what did not fold.
- After a release that reads old logs better, `delete from game_films where source = 'rebuilt' and detail is not null` has those films made again after the next start; a `recorded` film is never worth deleting.
