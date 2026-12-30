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
