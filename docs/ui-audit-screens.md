# Audit of the screens outside the table

What the common jobs cost on every screen but the game table, ranked by how often a player meets a problem times how bad it is, with the measure each change is held to.

A step is one press or one choice; opening a select and choosing from it are two. Typing counts apart. "Before" is `origin/main`; both versions run as production builds against the same server and database, at 1400x900 unless a size is named. Seconds are those of a script that presses at once: the waits, without the time a player reads.

## The common jobs

| Job                                          | Before                                                | Now              |
| -------------------------------------------- | ----------------------------------------------------- | ---------------- |
| A guest's first game against bots, from Play | 7 steps, 4.4 s                                        | 2 steps, 2.6 s   |
| A deck of mine against bots, from Decks      | 7 steps, 3.1 s                                        | 2 steps, 1.6 s   |
| A precon against bots, from Precons          | no way there: the game waits for a second player      | 2 steps, 1.8 s   |
| Change a deck and play it, from the builder  | 8 steps, 2.4 s                                        | 2 steps, 1.9 s   |
| Import a deck with one misspelled name       | 6 steps, 2.4 s                                        | 4 steps, 1.4 s   |
| Invite friends: from Play to a copied link   | 3 steps, the link below the window at all three sizes | 3 steps, in view |
| The same with my deck already chosen         | no such way                                           | 4 steps          |
| Find one deck among 300                      | 89 windows of scrolling                               | type a word      |
| Find an old game among 60                    | 4.2 windows of scrolling                              | type a name      |

## Findings, ranked

How often: 3 every visit, 2 most evenings, 1 now and then. How bad: 3 a dead end or a wrong turn, 2 many needless steps, 1 a stumble.

| Score | Finding                                                                                                                        | State |
| ----- | ------------------------------------------------------------------------------------------------------------------------------ | ----- |
| 9     | Play on a precon opens a game that waits for a second player, with no way to add a bot there                                   | fixed |
| 6     | A deck cannot be played from where it is shown: the player goes to Create, sets bots, chooses the deck again and presses Ready | fixed |
| 6     | The invite link stands below the window in the lobby at 1400x900, 1280x720 and 390 px                                          | fixed |
| 6     | Four filled buttons compete on Play                                                                                            | fixed |
| 6     | A long deck list has no search; a phone shows little more than two decks                                                       | fixed |
| 4     | The end of a game against bots leads through the whole create form to the next one                                             | fixed |
| 4     | On a phone the lobby's deck chooser is a window and a half below a Ready button that waits for a deck                          | fixed |
| 4     | The deck preview in the lobby slides under the Ready bar, "Use this deck" with it                                              | fixed |
| 4     | In a window under 700 px high the same button is cut off by the edge of its panel, and no deck tile is whole                   | fixed |
| 5     | From ten open games up the first Join leaves a phone's first screen: the count wraps Refresh, the filters take three lines     | fixed |
| 5     | Play on a deck row, a precon and in the builder has no border and reads as switched off beside the outlined Edit               | fixed |
| 6     | The empty list of open games offers a lobby and a code, not the game against bots                                              | fixed |
| 4     | The card search of the builder starts under 300 px of filters on a phone                                                       | fixed |
| 4     | The host's join code lives in one tab: another tab or device cannot invite                                                     | fixed |
| 3     | An address without a page shows two bare words and no way on                                                                   | fixed |
| 3     | A misspelled line of an import is found, but correcting it means going back and searching the text                             | fixed |
| 3     | A failed list of tournaments has no Retry                                                                                      | fixed |
| 2     | Games against the same bots read alike in My games                                                                             | fixed |
| 2     | "Create a game", "New game" and "Create" name one act; "Tutorials" and "Learn" one page                                        | fixed |
| 2     | Small selects are 32 px high on touch                                                                                          | fixed |
| 2     | The sign-in form lists the rules for new passwords                                                                             | fixed |
| 2     | The Delves page opens with an empty box above its form, and its timers are cut off on a phone                                  | fixed |
| 2     | A delve is joined only by typing its code                                                                                      | fixed |
| 2     | The builder's deck pane on a phone holds about 470 px of controls above the first card                                         | fixed |
| 6     | A press on a deck in the lobby only shows it: Ready then plays the old deck unless "Use this deck" is pressed too              | fixed |
| 4     | A rematch against the same bots goes through the quick game form again                                                         | fixed |
| 3     | A pasted deck list waits for Read list, and then for a name                                                                    | fixed |
| 2     | The create page explains each choice twice, and Seats start under the first screen at 1280x720                                 | fixed |
| 1     | Names on plain spans, a skipped heading level and two contrasts under 4.5:1 in Delves, the builder and the lobby               | fixed |

## Predictions

"Predicted" stands before the measurement; for P9 to P20 it is written while or shortly after the change is built, so those are weaker evidence. A change that does not reach a better measure than the live version is taken out.

| Id  | Job                                        | Change                                                                                                     | Measure                                                               | Live                                               | Predicted                  | Measured                                                                                   |
| --- | ------------------------------------------ | ---------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------- | -------------------------------------------------- | -------------------------- | ------------------------------------------------------------------------------------------ |
| P1  | Play a deck of mine against bots           | Play on every deck row; the choice of opponents is remembered; the game starts without a stop in the lobby | steps from Decks to the table                                         | 7                                                  | 2                          | 2 (3.1 s to 1.6 s)                                                                         |
| P2  | Change a deck and play it                  | Play beside Save in the builder, which saves first                                                         | steps from the changed card to the table                              | 8                                                  | 2                          | 2 (2.4 s to 1.9 s)                                                                         |
| P3  | Play a precon against bots                 | the same dialog on Precons                                                                                 | steps from Precons to the table                                       | no way there: the game waits for a second player   | 2                          | 2                                                                                          |
| P4  | First game of a new player                 | "Play against bots" on Play                                                                                | steps from Play to the table, a name typed                            | 7                                                  | 2                          | 2 (4.4 s to 2.6 s)                                                                         |
| P5  | Find one deck of hundreds                  | a search on Decks                                                                                          | presses and scrolls to its row among 300 decks                        | scroll of about 40 windows                         | type a word                | 89 windows to a word; the page opens with 1.4 to 1.8 s of main thread, 3.0 to 3.7 s before |
| P6  | Know what to press on Play                 | one filled button in the header and page together                                                          | filled buttons on the first screen of an empty Play page              | 4                                                  | 1                          | 1                                                                                          |
| P7  | See decks on a phone                       | a phone keeps Delete in the row's menu                                                                     | height of a deck row at 390 px                                        | about 185 px                                       | under 150 px               | 150 to 226 px, 214 to 290 px before: better, short of the prediction                       |
| P8  | See precons on a phone                     | filters in two columns                                                                                     | rows of precons on the first screen at 390 x 844                      | 2                                                  | 3 or more                  | 2: rows are shorter, no third one fits; the prediction fails                               |
| P9  | Find an old game                           | a search over players, state and result on My games                                                        | presses and scrolls to one game among 60                              | scroll of about 5 windows                          | type a name                | 4.2 windows to a name                                                                      |
| P10 | Leave a dead end                           | "Create game" on the pages without decks opens the form, as its name says                                  | steps from the notice to the form                                     | 2                                                  | 1                          | 1                                                                                          |
| P11 | Recover from a failed list of tournaments  | Retry on the error                                                                                         | presses                                                               | none: reload the page                              | 1                          | 1                                                                                          |
| P12 | Invite friends                             | "Copy invite link" beside the lobby's heading                                                              | bottom of the button past the window at 1400x900, 1280x720 and 390 px | 43, 223 and 318 px below                           | in the window at all three | in the window at all three                                                                 |
| P13 | Sign in                                    | the rules for a new name and password only where one is made                                               | lines of rules on the sign-in form                                    | 2                                                  | 0                          | 0                                                                                          |
| P14 | First real game after the course           | the finished course's main button starts a quick game                                                      | steps from Learn to the table                                         | 3 (Play, Quick game, Start game)                   | 2                          | 2, counted from the page, not timed                                                        |
| P15 | Correct a misspelled line of an import     | a button beside the line for each name that may be meant                                                   | presses, and searches for the line in the list                        | 2 and 1                                            | 1 and 0                    | 1 and 0                                                                                    |
| P16 | Look through decks in the lobby            | "Use this deck" above the verdict, the preview no taller than its place                                    | pixels of the preview under the Ready bar at 1400x900                 | 10 or more, the button itself with an illegal deck | 0                          | 0 (12 px of room); the list beside it is 16 px lower                                       |
| P17 | Tell two games against the same bots apart | My games and Continue name the player's deck                                                               | rows that read alike among three games against three bots             | 3                                                  | 0                          | 0                                                                                          |
| P18 | Choose a deck as a guest on a phone        | "Choose a deck" beside the Ready that waits for one                                                        | windows to scroll to the deck chooser at 390 x 844                    | about 1.5                                          | 1 press                    | 1 press; the chooser itself stands 16 px lower                                             |
| P19 | Find a card on a phone                     | the filters of the card search behind one button                                                           | top of the first hit at 390 px                                        | 540 px                                             | under 270 px               | 235 px, 527 px before                                                                      |
| P20 | Play again after a game against bots       | the game's end offers a quick game, which opens on the last deck                                           | steps from the end of a game to the next table                        | 7                                                  | 2                          | 2, counted from the page, not timed                                                        |

## Against live in the web bench

`web/bench/run.mjs --a origin/main --b ui56-screens`, 60 flows at three sizes: no main measure differs, because its flows do not play the jobs above (us4). It names three flows as worse:

| Flow        | Worse in                                          | Why it stays                                                                                                                                |
| ----------- | ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| precon-play | 21 more words to read                             | the dialog asks whom to play, which otherwise comes after it in a lobby; from the ready-made deck to the table takes two steps              |
| deck-delete | one press more at 390 px, none at the other sizes | a choice: on a phone Play stands on the row, one press away, and Delete, a rare act that asks first anyway, pays with one press in the menu |
| kicker      | one window more at 390 px in one of two runs      | the game table, which these changes leave alone                                                                                             |
