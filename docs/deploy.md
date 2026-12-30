# Deployment

How a release reaches the k3s cluster and how the game runs there. To release: [Release](#release). When something is wrong on the cluster: [Operations](#operations).

## Release

Before: `scripts/check.sh release` is green ([testing.md](testing.md)), the change is pushed to `origin/main` and no game is running. Then, from a clean `main`:

```sh
scripts/release.sh                     # the next patch after the latest vX.Y.Z
scripts/release.sh v0.2.0              # a chosen tag
scripts/release.sh --rollback v0.1.3   # back to a tag the registry holds; builds nothing
```

The script stops with one sentence when something is missing. It needs:

- `docker`, `git` and `curl`, and the registry over Tailscale (`MTG_REGISTRY`, default `100.96.184.94:30500`);
- a clone of the manifests repo without uncommitted changes (`MTG_MANIFESTS`, default `~/private/Clusterforgers/k3s-cluster-manifests`);
- `main` checked out, clean and equal to `origin/main`, and a tag that neither git nor the registry holds (not for a rollback);
- `kubectl` for the check of running games and the wait for the rollout. Without it both are skipped, and ArgoCD syncs within a few minutes.

What it does:

1. builds both images with the persistent buildx builder `magic-release` and pushes `magic-server:<tag>` and `magic-web:<tag>`;
2. refuses while a game is running (`--even-if-games` overrides);
3. sets `tag:` in `apps/magic/values.yaml` of the manifests clone, commits and pushes;
4. tags the commit and pushes the tag;
5. asks ArgoCD to refresh and waits until both Deployments run the tag.

A rollback does steps 2, 3 and 5.

| Trouble | Way out |
|---|---|
| Refused by a running game | The images are in the registry already, so the same tag is refused a second time. Once the game ends, `--rollback <tag>` rolls them out; tag the commit by hand |
| ArgoCD has not applied the tag, or the rollout fails | `kubectl -n argocd get application magic`, then Operations. `--rollback <older tag>` returns to what ran before |
| Rollback across a schema change | Migrations only move forward: it needs a fix forward |

Releases go between games. A restart resumes the running games from their logs, but a release that changes a card's rules fails the stored games that use it ([server.md](server.md), Deck check).

## Parts

- `deploy/server.Dockerfile` builds `mtg-server` and `mtg-cli` into one Debian slim image (user 10001) that carries its tag as `MTG_RELEASE`; `deploy/web.Dockerfile` builds the client and serves it with nginx (`deploy/nginx.conf`: precompressed `.gz` twins, `/assets` cached for a year, every other path is the client). Both are `linux/amd64`.
- The Helm chart `apps/magic` of the `k3s-cluster-manifests` repo runs them in namespace `magic`, pinned to `queen`:
  - a Postgres StatefulSet;
  - the server: one replica, `Recreate`, an init container running `mtg-cli migrate`;
  - the web, and one Ingress on `magic.hivemindcloud.dk` (`/api`, `/ws`, `/healthz` to the server, the rest to the web);
  - a post-sync Job running `mtg-cli compile --all` and then `mtg-cli coverage --all --snapshot`;
  - the CronJob `magic-ingest` (Card data).
- Secrets, DNS, backups and restore are described in that repo, in `magic.md` of its docs folder.
- The server sits behind the nginx ingress: `MTG_TRUSTED_PROXIES=1`, `MTG_COOKIE_SECURE=1`, `MTG_ALLOWED_ORIGINS=https://<host>`. Chart values: `server.registration` sets `MTG_REGISTRATION`, `server.admins` sets `MTG_ADMIN_USERNAMES` (Accounts), `server.imageCacheMiB` sizes the picture volume. `MTG_SEED` stays unset. Every variable: [server.md](server.md), Configuration.

## Accounts

`MTG_ADMIN_USERNAMES` (chart `server.admins`, a list) names the accounts that make the others (`POST /api/admin/users`, the client's Accounts page); `MTG_ADMIN_USERNAME` (`server.admin`) adds one more. At every start the server marks the named accounts admin and clears every other, so a name taken off the list loses admin at the next start; a name without an account logs a warning and creates nothing. With `MTG_REGISTRATION=closed` nobody else registers.

A fresh install, or a recovery when `server.admins` names no account:

1. Set `server.registration` to `open` (and, for a recovery, add the new account's name to `server.admins`), roll out.
2. Register the owner's account through the client.
3. Set `server.admins` to that username and `server.registration` to `closed`, roll out, sign in: the account menu shows Accounts.

Do the steps without a pause: while registration is open anyone could take the name. No admin account can be deleted and no admin sets another admin's password; an admin who forgot theirs is taken off `server.admins`, rolled out, given a new password from another admin's Accounts page and added back.

## Card data

The CronJob `magic-ingest` runs `mtg-cli refresh` daily at 04:00 Europe/Copenhagen with its own cache volume (`magic-card-cache`, `MTG_CACHE_DIR=/cache`): it fetches Scryfall and MTGJSON, loads what changed and records the run ([data-sources.md](data-sources.md), mtg-cli). While a game runs it loads nothing and records the run as deferred. A refresh by hand: `kubectl -n magic create job --from=cronjob/magic-ingest ingest-$(date +%F)`. Pictures load from the Scryfall CDN as games ask for them and stay in the picture volume.

## Operations

Read-only checks from a machine that reaches the cluster:

- State: `kubectl -n magic get deploy,pods`, `curl -s https://magic.hivemindcloud.dk/healthz`, logs with `kubectl -n magic logs deploy/magic-server -c server`. A move over 250 ms logs a `slow move` warning with the time of each stage (target `mtg_server::moves`; [performance.md](performance.md), Profile).
- `/healthz` body: `ok`; `ok (N slow, M given up)` while games compute for long and the rest plays on (look for `a game's work was given up` in the log, which names the game); 503 `stuck: …` when slow moves hold every game thread ([server.md](server.md), Game work).
- Probes for the chart, all `GET /healthz` on the server with `timeoutSeconds: 5`. A restart loses no saved move: every game resumes from its log.

  | Probe | `periodSeconds` | `failureThreshold` | Why |
  |---|---|---|---|
  | `startupProbe` | 10 | 90 | The route answers once the cards and stored games are loaded, up to 15 minutes |
  | `livenessProbe` | 15 | 8 | A restart after 2 minutes, eight times the move limit, so no single slow move causes one |
  | `readinessProbe` | 10 | 3 | |
- Cards marked to fix: `kubectl -n magic exec deploy/magic-server -c server -- mtg-cli fix-marks --limit 30`.
- Failed games (each an engine or server bug to reproduce): `kubectl -n magic exec magic-db-0 -- psql -U magic -d magic -Atc "select id, failure_reason, failure from games where status = 'failed' order by created_at desc limit 10"`.
- Backups: a nightly CronJob dumps the database to its own volume on queen and keeps the newest 14; copy a dump off the machine from time to time.
- Films of finished games ([replays.md](replays.md)) add about 0.25 MB a game to the database and to every dump (half the games under 0.12 MB, the longest known 2.4 MB), a quarter to a third of the game's log. They are compressed already, so a dump does not shrink them.
- How many films there are, by source, and the finished games that have none yet: `kubectl -n magic exec magic-db-0 -- psql -U magic -d magic -c "select coalesce(f.source, 'not filmed yet') as source, count(*) as games, count(*) filter (where f.steps = 0) as nothing_folds, count(*) filter (where f.head ->> 'cut_short' is not null) as cut_short from games g left join game_films f on f.game_id = g.id where g.status = 'finished' group by 1 order by 1"`. `game_films.detail` says for the operator what did not fold.
- After a release that reads old logs better, `delete from game_films where source = 'rebuilt' and detail is not null` has those films made again after the next start; a `recorded` film is never worth deleting.
