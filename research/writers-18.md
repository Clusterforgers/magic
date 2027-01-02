How many of the most played drafts are wrong before a blind reading, what they share, and how many a second reader still finds.

## Order
As in `writers-17.md`. `writers-18-blind.tsv` holds the first readings of the 150 most played drafts that no blind reader had read, `writers-18-second.tsv` the second readings of a sample of 30. The plays are in `cl18_readings.play`, those of the shared causes with a near miss in `cl18_rulings.play`.

## Rates
Wilson intervals at 95 %, before any mend.

| reading | cards | wrong |
|---|---|---|
| first reader, drafts before promotion | 150 | 12 of 150, 8.0 % (4.6 to 13.5) |
| second reader, after the mends | 30 | 2 of 30, 6.7 % (1.8 to 21.3) |

## What the readers found
| cause | cards | state |
|---|---|---|
| damage "to the player or planeswalker it's attacking" dealt to a battle | Myr Battlesphere and 6 more | mended in the engine |
| the player an equipped creature attacks taken for the player the Equipment attacks | Mage Slayer | mended in the card |
| a choice of "none or two" modes played as ready pairs | Shadrix Silverquill | mended: `none_or_most` |
| a permanent that can't be sacrificed may be chosen for it | Fandaniel, Largepox, Innocent Traveler, Catch // Release | mended; the checker asks for it |
| phases "after the second main phase" made by a trigger that can be countered | World at War | mended: `after_second_main`; the checker asks for it |
| "that player's turn" read as the one active player, where a team shares the turn | Defense Grid, Price of Glory | mended; the checker asks for it |
| a choice of two offers the one that is impossible | Eladamri and every `Either` | mended in the engine |
| a card that went elsewhere counts as put onto the battlefield | Expand the Sphere and every count of a move | mended in the engine |
| "all others attack too" asks for more than the limits on attackers leave room for | War's Toll, Viashino Bey | mended in the engine |
| a keyword counted without its variants ("hexproof from", "partner with") | Akroma, Odric, Selective Adaptation, Indominus Rex, Mwonvuli Beast Tracker | mended |
| two kinds of counters of one sentence put one after the other | Elspeth Resplendent and 17 more | mended in the engine |
| a search of two zones for any cards finds fewer | Doomsday | mended in the engine |
| a player bound by a choice is no one to a rule that lasts | The Black Gate | mended in the engine |
| one search told as one for each creature | Winds of Abandon | mended in the draft |
| a limit on untapping held for a player who untaps in another's turn | Winter Orb and every untap limit | mended in the engine |
| a creature put onto the battlefield blocking counts as declared | Ride Down | mended; the checker asks for it |
| "the next end step" counted from the damage, not from the spell | Sacred Boon, Scars of the Veteran | mended in the drafts |
| a modal double-faced card an effect plays offers no land on its back | the 18 proven cards and 3 drafts that let a card be played as they resolve | mended in the engine |
| "the attacking player" read as whoever controls the attackers now | Norn's Decree and 9 more (second reader) | mended in the engine |
| an attacking token a replacement adds is not aimed where an "enters with" effect is in play | Delina, Infantry Shield and every added attacker (second reader) | mended in the engine |
| a yes or no asked without words | Magar of the Magic Strings, Noble Heritage | mended; a test reads the words of every offer of every card and draft |

## What is left
The 220 drafts read and right (150 here, 70 of `writers-17-blind.tsv`): 4 are proven with their words, the words of most others stand on no second card; `state` in the tables says which. Barrin's Spite and Retribution let their controller choose, of two targets, one that can't be sacrificed.

`unproven.txt` holds 27 cards: the 35 of `unproven-87.tsv`, all read and right, less the 8 whose clauses read back. Of these 8, 5 had their words all along and were held back by a guard of the checker (words in quotes, a card returned "from your graveyard", a title with the card's own name, a row "3 — ..." of a die roll). Each clause of the 27 is printed by its card alone, in whole or in its core.

`one_card_rows.txt` holds 638 rows: with the 568 whose first wording stands on one card cut together, one card alone still reads; its row is gone, and so is the row of Bioshift, whose words Simic Guildmage shares.
