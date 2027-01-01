What stops a player in whole games of the ways beside the plain table, how often it comes back, and what is mended by its cause.

Sixteen games by `web/bench/ways.mjs` (`docs/ui-measure.md`, The other ways to play): a Delves fight with two heroes from the lobby to the rewards, Two-Headed Giant, a free-for-all of six and a duel without commanders, each at 1400x900, 1280x720, 390x844 and 844x390, two people in browsers of their own, nine minutes a game. In the duel a third person watches from the table and from both sides, and the film is opened from both sides afterwards. The people are a script, so what they look at twice is read from the pictures by hand.

## What is mended

| Where                          | What a player meets                                                                                                     | How often                                         | Mend                                                                                       |
| ------------------------------ | ----------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| Every game watched from a side | The table speaks to the spectator as to the player: "You: deciding", stops, a Commands tab, "Passing for you", the tour | the whole game                                    | `useViewerSeat` names nobody "you" for a spectator or in a film                            |
| Films                          | A jump or a change of sides plays flights, arrows and the turn banner of the way between                                | every jump                                        | The effects are cleared when a picture replaces the one before                             |
| Delves on a phone              | The menu button stands half outside the window beside the phase pill                                                    | every turn of the boss                            | The turn's name gives way first, and the boss goes by its name before the epithet          |
| Two-Headed Giant               | The log and the strip say twice that nobody attacks                                                                     | every team turn                                   | `logFold.ts` tells a declaration once                                                      |
| Two-Headed Giant, 844x390      | "Shared" beside the life pushes the name of your own pod down to a letter                                               | the whole game                                    | The word goes on a low window; the smaller figure and the spoken text say it               |
| Every way, 844x390             | The clock's words break over four lines beside the asking card                                                          | every question with a clock                       | They have one line of their own                                                            |
| Every way, a phone             | The quoted clause writes `{1}` for a mana symbol                                                                        | every such clause                                 | The symbols are drawn                                                                      |
| Watching at the side           | The names of the sides are cut, the clock's line lies over the last buttons                                             | names over four letters; half the timed questions | The dock fits its columns to the names; the line has room                                  |
| The lobby of Delves            | The deck picker leaves the decks no room on a low window, and decks show below its buttons at 390 and 1280              | every run                                         | The decks come first, the preview only beside them, the buttons stand on the dialog's edge |
| The lobby                      | A deck that breaks a rule unrolls its list under the Ready bar; a friend sits down against the host in Two-Headed Giant | every such deck; every such game with bots        | The warning folds on a low window; people fill the host's side first                       |
| The deck choice                | It opens on "Your decks", which is empty                                                                                | every new friend                                  | It opens on the first source that has decks                                                |
| The rewards                    | A reward taken says "No effect"                                                                                         | every reward                                      | It says what was taken                                                                     |
| Moments of a film              | One card is named for the damage of a whole attack ("Goblin Piker hits for 6")                                          | each such attack                                  | The server marks that others hit beside it, and the moment says so                         |

## What stays

- Of the priority stops 2 to 30 in a game offer nothing but to go on, most of them in the player's own second main phase (duel about half of them, Two-Headed Giant 3 to 20, a Delves fight up to 13, six seats 2 to 11). When a player is asked is not changed here.
- The question whether a commander returns shows the whole text of the commander above it in the Stack panel; the question and its answers stay in the window.
- At 390x844 the page after a game shows one seat of its list before it scrolls.
- A list button on the low pod of 160 px leaves its name about two letters, so the pod has none (ui88a).

## Measured

Sixteen flows of these ways at 1400x900, 1280x720 and 390x844 against the version before (`web/bench/run.mjs`, one play each): the same presses, questions and expert time in every flow, 0.6 fewer words to read, no flow worse.
