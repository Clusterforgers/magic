# Measuring the interface

How a new version of the interface is compared with an old one: the flows, the measures, what counts as better, the readers and the runner (`web/bench/`). A change of the interface is merged only when it is better by [What counts as better](#what-counts-as-better).

| Question                                                   | Section                                                                                                                    |
| ---------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| Compare two versions; the runner's options                 | [Run](#run)                                                                                                                |
| Add or change a flow, and set its `fewest`                 | [Flows](#flows), [Fewest](#fewest)                                                                                         |
| What is measured and which change matters                  | [Measures](#measures), [Expert time](#expert-time)                                                                         |
| Is it better, may it be merged                             | [What counts as better](#what-counts-as-better), [Results](#results)                                                       |
| What a screen says to somebody who sees it first           | [Readers](#readers), [Moments](#moments), [Since your last turn](#since-your-last-turn), [Crowded tables](#crowded-tables) |
| Find questions that say too little; count what a play asks | [What a question says](#what-a-question-says), [How many questions a play asks](#how-many-questions-a-play-asks)           |
| Play whole games; ask what just happened                   | [An evening](#an-evening), [The other ways to play](#the-other-ways-to-play), [What happened](#what-happened)              |
| Which finding to mend first                                | [Ranking findings](#ranking-findings)                                                                                      |
| Trust the runner; what it cannot see                       | [Controls](#controls), [Limits](#limits)                                                                                   |

## Run

```sh
node web/bench/run.mjs --a origin/main --b HEAD          # both versions, every flow, every size
node web/bench/run.mjs --a origin/main                   # one version: its numbers and its worst flows
node web/bench/readers.mjs prepare --run <dir>           # the pictures and goals for fresh readers
node web/bench/readers.mjs score --run <dir>             # their answers, scored into the report
node web/bench/ways.mjs --at <web> --out <dir>           # whole games of the ways beside the plain table
node web/bench/words.mjs <films> <out> [seat|watch]      # how often each line of the log comes up in recorded bot games
```

How fast the pages load and answer is measured by `web/bench/speed.mjs` ([performance.md](performance.md), Web client).

Under a memory limit (`ulimit -v`) node needs `NODE_OPTIONS=--disable-wasm-trap-handler`: it reserves address space for every WebAssembly memory. A single play varies by a few words; `--repeats 5 --only <flow>` tells whether a flow the whole set calls worse is.

| Option             | Does                                                                        |
| ------------------ | --------------------------------------------------------------------------- |
| `--out <dir>`      | where the report goes (default `web/bench/out/<a>-<b>`, not committed)      |
| `--only <ids>`     | these flows only; the report says it is partial                             |
| `--flows <file>`   | flows from another file (the holdout)                                       |
| `--patch-b <file>` | builds B with a patch over its ref (the control that is worse on purpose)   |
| `--repeats <n>`    | plays of each flow at each size on each version (default 1)                 |
| `MTG_BENCH_SIZES`  | the sizes played, `1400x900,390x844,844x390`, in place of those of the flow |
| `--no-pictures`    | takes no pictures of the starts, which the readers need                     |

- A run over every flow takes about fifteen minutes for two versions on four cores, builds apart.
- A version is a commit. Its web is built as it ships and once more with the development pages; its server is `cargo build --example bench_table`. Builds are kept by content in `~/.cache/magic-bench` (`MTG_BENCH_CACHE`), so versions with the same crates share one server and a second run builds nothing.
- `bench_table` (`crates/mtg-server/examples/`) is the real server plus one address that starts a game from named cards. An example never enters a release build. The runner lays its own copy over the ref it builds. The server is built unoptimised: from nothing in about four minutes, the web in about two.
- Builds and servers run under a 12 GB limit (`ulimit -v`). The browser does not: Chromium reserves more address space than that before it draws anything.
- Both versions get the same tables, the same card records and the same seats across, and are played in turn by the same worker, the first of the pair alternating, so a busy machine slows both alike.
- Sizes: 1400x900 and 1280x720 with a mouse, 390x844 with touch.

## Flows

A flow is one thing a player wants: a start, a goal in plain words, the steps, the fewest presses and a check that the goal was reached in the game itself (the view of the seat across or the answers the page sent). The pages beside the table are checked by their address, the state of a control or the words that say it is done.

- `flows/table.mjs`: real games. Every kind of question of `DecisionKind` has a flow. `weight` says how often a case comes up: 3 every turn, 2 most games, 1 rarely; the means over all flows are weighted by it, so a gain on rare cards cannot hide a loss on common ones.
- `flows/mana.mjs`: lands that make more than one mana (a boss's modifier, an enchanted land, a changing one), mana left over, a raised cost and kickers that cannot both be paid. A seat's `boss` puts a fight's emblems and sheet on a real game.
- `flows/options.mjs`: cards that offer more than can be paid for.
- `flows/once.mjs`: one play that holds several choices: targets of several kinds, a cost with its cards, a may with its card, a mode or a way to cast with its target, the card that pays with its target.
- `flows/abilities.mjs` and `flows/asks.mjs`: the kinds of play a Commander table meets, each with its most played card ([ui-abilities.md](ui-abilities.md)).
- `flows/hard.mjs`: the plays of several cards, modes or orders that take the most steps ([ui-abilities.md](ui-abilities.md), How often, and how hard).
- `flows/sight.mjs`: questions a fresh reader answers at first sight ([Moments](#moments)), played to their end.
- `flows/reading.mjs`: reading a card without playing or choosing it, and its commands. A card played by mistake is a goal not reached.
- `flows/late.mjs`: the late game, crowded four-seat boards from the decks of the repository: many equal tokens, eight triggers at one upkeep, a stack of six, an attack with fifteen creatures at three players and the block against it, a board wipe, and one yes or no asked by nine equal triggers.
- `flows/decks.mjs`: a marked deck mended, a commander chosen, lands counted, a precon made one's own, a closed import taken up again ([The way to a deck](#the-way-to-a-deck)).
- `flows/screens.mjs`: the pages beside the table. `invited` starts on the invite link of a friend's table, `begun` on one whose game has started, `finished` on the end screen of a game with a friend, `out` in a game that goes on without you, all on the real server.
- A step names what a player sees (`hand Doom Blade`, `card Hill Giant @1`, `button Confirm`), not a place in the page's code. `button A|B` takes the first of the names that is there, a trailing `*` matches the start of a name, `field L = text` types, `css X << a|b` pastes the lines a and b (one chord).
- `pick Elf until button Confirm*` presses again while Confirm stays off, for a version whose first press only shows the card. `owed button Confirm payment` is a press only while the app asks for mana: a payment with one way makes itself. `pass`, always last, presses the main button for as long as the goal is not reached, so the passes a version asks for are counted and not assumed.
- `comes` gives a flow whose next question waits for another seat more time (ms) for its targets to come.
- Two presses are at least 320 ms apart, as a hand needs, and the aim is taken after the wait: the table takes no press on the pass button for 300 ms after a payment.
- A step is a press on its target; a word before it says another act: `rest` brings the mouse over it, `hold` keeps the press down until it counts as held, `right` is the other mouse button, `wheel` and a finger's `swipe` scroll. `done` gets in `read` the cards whose large picture showed its last line.
- `touch` holds the steps of a phone where it has another path. A target outside its scrolling list is scrolled to, as a player would.
- A flow whose path changes on purpose gets a second entry in `ways` with `since` (and the old one `until`) the commit that changed it. When a branch is merged as one commit, these name that commit; the runner refuses a commit that neither version nor HEAD holds. The runner takes the ways a version has, plays each and keeps the one with the least expert time. No number of a flow is ever written by hand except `fewest`.
- `account` answers the pages' requests from `lib/account.mjs`: a player with decks, precons and past games (`signedIn: false` for a guest). `before` are steps that lead up to the start and are not measured; `otherTab` opens the same address in a new tab after them, or with `'first'` the one the flow began with.
- `keyboard: true` plays a flow without a pointer (`-keys` flows): every target is walked to by Tab and the arrows and pressed with Enter, A leads to the answers, the main button has Space, and `key Enter` presses one key. Each key counts as a press and as 280 ms; `arrows` on a way marks a version where an arrow lands on the cards.
- `watch: true` opens the table as a spectator. The bench server has no accounts, so the page watches through the sockets of the seats, less their questions and, from the table's side, their hands (`bridge` in `lib/table.mjs`), while that seat waits at the question its `lead` names.
- The boss table is the development page over a made-up fight (`boss-*`), since a real one needs an account and its run. Two-Headed Giant is a real game (`team-*`).
- `lead` in the flow's file plays up to the question a flow is about over the seat's socket, so what comes before is the same on both versions and is not measured.

### Fewest

`fewest` is what the rules leave a player who has made up their mind, whatever the interface: one press for each choice with more than one sensible answer (the card, its target, its mode, its number), one press to finish a choice of open size (attackers, blockers, several cards), and nothing else. Paying from lands is no choice unless the goal says which lands. It is the floor both versions are held against, not a target every flow can reach.

## Measures

| Measure                     | Read from                                                                        | Better | Matters in a flow | Matters over all |
| --------------------------- | -------------------------------------------------------------------------------- | ------ | ----------------- | ---------------- |
| Clicks                      | presses until the goal is reached                                                | less   | 1                 | 0.1              |
| Questions one after another | steps at which a new question or window waits for the player                     | less   | 1                 | 0.1              |
| Windows opened              | dialogs, menus, sheets and choice windows that appear                            | less   | 1                 | 0.1              |
| Expert time                 | the model below                                                                  | less   | 200 ms            | 100 ms           |
| New words to read           | words a press brings on screen, outside cards and the log                        | less   | 5                 | 2                |
| Boxes that moved            | controls, cards and regions that stand elsewhere (over 4 px) after a press       | less   | 3                 | 1                |
| Boxes moving by themselves  | controls, cards and regions that move at the start while nobody presses anything | less   | 1                 | 0.1              |
| Layout shift                | the browser's layout-shift score over the flow                                   | less   | 0.05              | 0.02             |
| Frames over 50 ms           | long tasks after a press: work that holds the page for more than 50 ms           | less   | 3                 | 1                |
| Click to first change       | the click to the first frame with a change, the middle one of the flow           | less   | 50 ms             | 20 ms            |
| Accessibility faults        | elements axe-core faults (WCAG 2 A and AA) on the start screen                   | less   | 1                 | 0.2              |
| Contrast faults             | those of them that are about contrast                                            | less   | 1                 | 0.2              |
| Smallest side pressed       | the smaller exposed side of the smallest target on the path                      | more   | 4 px              | 2 px             |
| Controls under 44 px        | on the start screen, touch only; none under a window                             | less   | 1                 | 0.5              |
| First click right           | readers                                                                          | more   | 25 points         | 5 points         |
| Question understood         | readers                                                                          | more   | 25 points         | 5 points         |

The first four and the readers' two are the main measures.

### Expert time

The keystroke-level model for a player who knows the way: 1350 ms to decide at each new question, 200 ms a press, 280 ms a key, 400 ms to move between mouse and keyboard, 500 ms to scroll to a target out of sight, and the travel to each target by Fitts' law, `230 + 166 log2(distance / size + 1)` ms with a mouse and `150 + 110 log2(distance / size + 1)` ms with a finger. Distance and size are measured in the browser; the size is the smaller side of what is not covered by something else. The pointer starts in the middle of the window. A pointer that already rests on the target, within half its size of the point, does not travel. Waiting for the page is not in it: that is the response measure.

## What counts as better

- A difference is B minus A of the same flow at the same size. In a flow the interval is over its sizes and repeats, over all flows it is over the flows, weighted; both are 95 % bootstrap intervals.
- `better` or `worse`: the interval excludes zero and the mean reaches what matters. `no difference`: the whole interval lies inside what matters. `unclear`: anything else.
- A flow got worse when a main measure is worse at any size, or when any measure but the response time, which needs many flows, is worse over its sizes. The report lists these flows first.
- B is **better** when at least one main measure is better over all flows, no measure is worse over all flows, and no flow of weight 3 got worse in a main measure.
- B is **worse** when a measure is worse over all flows and none is better.
- There is **no difference** when no measure is better or worse over all flows and no flow got worse.
- Everything else is **mixed**, and the report says where.
- A flow that A finishes and B does not makes B worse, whatever its numbers say.

## Readers

Readers are a stand-in for people: language models that see one picture and one goal and have never seen the app. They show what a screen says to somebody who reads it for the first time. They do not show what people feel, overlook in a hurry or learn, and a tie between readers is no proof of a tie between people.

- Each reader is a fresh agent with no code, no history and no word about versions. It gets at most one version of a flow and never the same flow twice, in random order, with file names that say nothing.
- For each picture (the start of a flow at 1400x900) it says where it would press first, in pixels, and in one sentence what the screen asks of it.
- The first click is right when it lands on a target that starts a way of the flow (12 px of grace): the first step of the path, or one of the flow's `also`, the other presses that start as good a way (either of two attackers). The question is understood when the sentence matches the flow's `asks`.
- On the live version readers press right first in 96 % of 480 readings and understand the question in nearly all. That is close to the ceiling, so they can show that a version got worse or that a weak screen improved (`watch-game` 0 %, `loop` 63 %), and hardly an improvement over all flows.
- All readers of a comparison are the same model. A small one is enough and nearer to a hurried newcomer; it sometimes mixes up two pictures of its packet, which costs both versions alike.
- At least 8 readers see each flow of each version. Shares carry Wilson 95 % intervals in one version; between versions the difference is over the flows.

### Moments

`web/bench/flows/moments.mjs` holds the 40 questions and moments that come up most in a four-seat Commander game, each with its table, the goal in one plain sentence, what it means and the presses that are right. `node web/bench/moments.mjs --ref <commit> --out <dir>` takes a picture of each at its size (half at 390 px) and writes where the right presses stand (`moments.json`); `--sizes` and `--only` take others. One fresh reader sees one picture and the goal and says what is asked, what they press first, what happens then and how sure they are; a press inside a right box is right. A new version is read by new readers, its pictures and the old ones mixed.

### What a question says

`question_words asks` plays the cards players play most and writes every question they ask, with the view of the seat that answers; the page reads each one back as it draws it, and the third step counts the questions that say too little:

```sh
cargo run -p mtg-protocol --example question_words asks 2000 asks.jsonl
node web/bench/asks.mjs --asks asks.jsonl --out words.jsonl --url <dev server>
node web/bench/asks-kinds.mjs words.jsonl [--list "names nothing"]
```

| Kind                                      | What counts                                                                                       |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------- |
| names nothing                             | an "it", "that card" or "that player" whose name the question has not said, or no question at all |
| a number that is not there                | "that many", "that much", an X without its number                                                 |
| rules language or broken words            | "a value for X", a condition or an event left in front, a list with "or" twice                    |
| not what the choice is for                | "Choose a creature."                                                                              |
| a button that does not say what happens   | a bare Yes or No, "Choose 3", a Confirm that may be pressed with nothing chosen                   |
| cut on a phone, its clause cut on a phone | words that end in "…" at 390 by 844                                                               |
| reads the same as another question        | the same words over another clause                                                                |

- A kind is a pattern over the words, so it finds candidates and proves nothing: fresh readers decide. `asks-readers.mjs prepare` draws the same moments with two versions of the page and deals them so that no reader sees a question twice; `judge` lists the answers without their version, for a judge who writes `judged/marks*.json` (each field right or not, and `unsaid`, how many the reader says the app leaves out); `score` holds them side by side. A reader says what is asked, which card asks, what the first button does and what it means to choose nothing.
- Two versions of the engine ask the same moments: the games are seeded and no bot reads a question's words.

`question_words asks-of <out> <card>...` asks the same of named cards, and `question_words say <card>...` prints the words of their "you may", options, triggers and delayed triggers.

The same example counts without a page: `question_words lines` the lines and target questions of every corpus card and draft that are not in the card's words, `question_words triggers` the triggers a player orders without a word of what they do, `question_words options` the options offered by their place and the "you may" without a question, `question_words later` the delayed triggers without a sentence of the card or without words, `question_words keywords` prints what every trigger a keyword adds says, `question_words games <every nth card> <seconds>` the questions of seeded games that say no more than that something is chosen. A card's own "Choose target creature." counts as such a question.

### How many questions a play asks

`cargo run -p mtg-testkit --example flow_count <file of card names> 4` plays four seeded bot games a card and prints, for each cast, activation and resolution, the questions it asks and the longest run of kinds. A question with one legal answer in sight counts as `auto`, since the table answers it. Bots reach the common questions of a card, not every one. Over 1,345 of the 1,500 most played cards 94 % of the casts and activations end in a payment, 73 % ask nothing but the payment and 3 % ask three questions or more at least once.

### An evening

`node web/bench/evening.mjs --ref <commit> --out <dir>` plays six whole four-seat Commander games against bots at the live pace, three at 1400 px, one at 1280 and two at 390, each with another precon and a fixed seed (`evening/decks.mjs`); `evening/person.mjs` answers in the page as a person would. `evening.md` holds for each game and turn the seconds waited for others and those a question stood, the questions and how many had one sensible answer, the presses, how often the eye changed its place and what moved under the pointer. A bot thinks by the clock, so two runs are nearly the same game and not quite: compare what a hundred turns cost, never single turns, nor an hour, which holds more turns of a quicker game. A question ends with an answer or a yield; what follows is waiting.

`--stack-stops Answerable` gives the player that level of the "Stack stops" setting; without it they hold the one an account starts with.

`--only commander-1400,duel-390,giant-844,boss-1400` plays an evening of one kind at one size instead: a four-seat Commander game, a duel, Two-Headed Giant or a boss fight at 1400x900, 390x844 or 844x390 (`KINDS` and `GAMES` in `decks.mjs`). Beside every question a picture is taken 0.9 s after what a player looks up for (`LOOKS_AT` in `evening/told.mjs`: a spell, an ability, an attack, damage, a death), and the record tells those events in words.

`node web/bench/readers.mjs walk --run <dir> --games duel-390 --moments 20 --from 0.15` deals one game to one reader, picture by picture in its order: whose turn it is, what happened since the picture before, what can be done, the press, what is expected of it, how sure they are from 1 to 5 and what they could not explain. `key.json` holds what was true at each. Bare passes one after another are left out.

`node web/bench/evening/again.mjs --run <dir> --walk <walk dir> --ref <commit> --out <dir>` shows the page of another commit the same game: an evening keeps every frame of the server (`frames.jsonl`), the page is fed them at the pace they came, and is pictured at the moments of the walk. The answers of two groups of readers then differ by the page alone. `--server <commit>` puts a server built before behind the page. One reader against another of the same pictures differs by a third in any one count, so give each side two readers at least.

`node web/bench/readers.mjs evening --run <dir> --moments 33 --readers 5` deals moments of the recording to fresh readers, who say whose turn it is, what just happened, what is asked and what they would press; a moment two or more misread is a finding.

`node web/bench/evening/hand.mjs --ref <commit> --out <dir> --games giant-390,boss-390` seats somebody who sees the screen alone, a person or a reader, at a table of bots: they touch, hold and swipe over HTTP, one port a game, and get the picture of what followed after those of what the others did meanwhile. `presses.jsonl` keeps every touch with its time. The player's diary of what they looked at twice, scrolled for or pressed again is the finding.

### The other ways to play

`node web/bench/ways.mjs --at <web> --out <dir>` plays each way beside the plain table whole, from the create form to what comes after, with every person in a browser of their own against the real server: `delve` (two heroes, the lobby, the map, a boss and its rewards), `giant` (Two-Headed Giant, a person and a bot a side), `six` (a free-for-all of six, two of them people) and `duel` (two people without commanders, a third who watches and changes sides, then the film from both sides). `--ways`, `--sizes` (also 844x390), `--minutes` and `--together` cut a run down. The server needs cards, precons and `MTG_TEST_HOOKS=1`.

For each person `record.jsonl` holds the questions, the screen's words and the presses, `frames.jsonl` the server's frames and `pictures/` a picture a question; `pages/` holds every page beside the table. What such games show, and how often, is in [`research/ways.md`](../research/ways.md).

The ways have flows of their own: `six-attack` and `six-burn` (who of five is hit), `watch-across` (a spectator changes sides), `replay-side` (the film from another seat), `delve-path` and `delve-relic` (the next room, a reward).

### Interruptions

`node web/bench/evening/interruptions.mjs <dir> [<dir of the other version>]` counts in the records of an evening what holds a player up, for a hundred turns with the interval over the games: every stop by whose turn it is and what is on the stack, every question by its kind, each with its presses and seconds; notices that cover buttons while a question stands; waits for the others and for the table's answer to a press; and what moves, scrolls or takes the focus with no press before it. `node web/bench/evening/rounds.mjs <dir> ...` tells how long an object stands on the stack before it resolves, by kind of table and by whether the player was asked meanwhile.

`STOPS_OUT=<file> STOPS_GAMES=<n> cargo test -p mtg-server --lib interruptions::count -- --ignored` plays `n` bot games of each kind of table (precons, decks that players built, a duel, Two-Headed Giant, a boss fight) through the server's own windows and writes every question with what the seat could do, what it did, and how many different tables the answers lead to. A payment also tells whether the table makes it (`best`) and which cards of the hand, the board and the library it would put out of reach (`lost`, always empty). With `STOPS_ALL=1` a seed plays the same game before and after a change, so each question is compared with itself. `STOPS_ANSWERABLE=1` gives every seat that stack stops level, and `responds` tells of each stop whether the seat held a response. `STOPS_SKIP_IDLE=1` gives every seat "Skip stops with nothing new to do", and `pinned`, `quiet` and `skips` tell of each stop whether a lasting stop of the seat asks it, whether the second main phase is quiet and whether that choice spares it. A change to the stops is judged on it by the moments it takes away at which somebody acted: none may be lost. A bot that never acts at a stop proves little, since bots miss plays people make; readers who are not told what is asked judge a sample of the stops.

What "Skip stops with nothing new to do" spares, for all seats together in 100 turns, with the plays a bot made at a spared stop ([idle-stops.md](../research/idle-stops.md)):

|                        | Stops without the choice | Spared           | Plays a player announces |
| ---------------------- | ------------------------ | ---------------- | ------------------------ |
| Commander, precons     | 594                      | 141 (130 to 152) | 0.4 (0.0 to 1.1)         |
| Commander, built decks | 507                      | 164 (147 to 183) | 1.3 (0.4 to 2.3)         |
| Duel                   | 698                      | 122 (102 to 145) | 1.6 (0.0 to 3.7)         |
| Two-Headed Giant       | 1,394                    | 297 (257 to 341) | 1.4 (0.0 to 3.3)         |
| Boss fight             | 1,006                    | 213 (187 to 246) | 0.0                      |

Each of those plays (15 in sixty games) was open to the seat in its first main phase of that turn as well, and a stop for one turn or Full Control for the next window brings the second main phase back. None is out of reach. With the choice on for every seat the stops nobody uses fall from 477 (410 to 540) to 298 (237 to 354) in 100 turns.

### Waits

`node web/bench/evening/waits.mjs <dir> [<dir of the other version>]` adds up where the table itself makes a player wait in recorded evenings: the time between two batches, or between an answer and the next batch, while no question of theirs stands, by what the table waited for, in 100 turns with the interval over the games. Nothing else may run on the machine: bots that wait for a processor look like a slow table. With fixed seeds both versions play much the same games, so a game is compared with itself.

Ten games wait 830 s in 100 turns (642 to 1,017), and 1,015 s (770 to 1,290) where a bot waits before every question of a play; game for game that is 13.7 % less a turn (9.3 to 17.5). The causes and what stays long on purpose: [waits.md](../research/waits.md).

### Faults

Five walkers under `web/bench/` look for what is wrong by themselves and write `found.tsv` (one line a kind of finding, how often, where) with a picture beside it; a run that finds nothing exits 0.

```sh
node web/bench/faults.mjs --ref <commit> --out <dir>                                  # whole games in the page
node web/bench/faults/around.mjs --at <web with a database> --out <dir>               # around one game, four people
node web/bench/faults/pages.mjs --at <web> --pages /,/new,/precons --presses 6 --out <dir>
node web/bench/friends.mjs --at <web with a database> --out <dir>                     # whole evenings of two to four friends
node web/bench/faults/asked.mjs --servers <json> --out <dir>                         # the joint questions with the keyboard alone
```

- `faults.mjs` plays the games of an evening's kinds (`--only duel-390,boss-844`, `--minutes 1`, `--seed`, `--theme`) as a person in a hurry (`faults/games.mjs`): presses twice, reloads, loses the connection, turns the phone, zooms to 200 %, leaves and comes back, opens and closes piles, menus and panels, presses commands, goes back a step and says an emoji between two answers; `--calm` leaves that out, `--deeds 'press a command,go back a step'` does only these, at every second answer. Three games at a time take the minutes of one: twelve kinds and sizes of a minute each take five.
- `around.mjs` walks four accounts with long names through the links of a new game, the lobby, a spectator who changes sides, a second window at one seat, the chat, a feedback sent from the table, a concession, the replay and the lists after it, in 25 s for three sizes.
- `pages.mjs` opens pages at every size and presses their controls in a seeded order; fifteen pages at one size with six presses take a minute.
- <a id="an-evening-among-friends"></a>`friends.mjs` plays an evening whole against the real server, each friend in a browser of their own (1400x900, 390x844, 844x390): the create form, the link, decks, a friend who comes late, free new hands, a stranger who watches, chat and reactions, a take-back, a connection lost inside an own question, a player who gives up and watches on, the end, the numbers, the film and the next game with other decks. The kinds are `four`, `bots`, `duel`, `giant` and `boss`, each `-light` or `-dark` (`--evenings`); `<evening>/` holds a picture of every page after every deed and `steps.json` what could not be done. The server needs cards, precons and `MTG_TEST_HOOKS=1`.
- `asked.mjs` answers the joint questions (`docs/ui-abilities.md`) with a press and with the keyboard alone and writes what a screen reader hears at each, how many keys each choice takes and where the focus lands after the answer, on cards with long names (`--plain` for short ones); `--sizes`, `--theme` and `--only` cut it down. `--servers` names the addresses of a page and a `bench_table` (`{web, server, orders, protocol}`).
- After every step a page is judged by the reach gate (`e2e/reachAudit.ts`), by `faults/watch.mjs` (words over words, words of nothing, a broken picture, one id twice, a control without a name; between two steps a focus that is lost, a region that moves, a scroll bar that comes and goes, a page that jumps), by its console and its refused requests, and at a table by `faults/state.mjs`: every life, count, card, turn and question on the screen against the server's own messages. What a second look 450 ms later no longer finds was on its way.
- A false alarm is taught to the walker where it arises, with its reason; a fault gets a test of its own, most often a stop or a check of the reach gate.

### What happened

`web/bench/flows/happened.mjs` holds the moments at which a player asks what just happened: who won and by what, what put a seat out of the game, what killed or exiled a commander, what waits on the stack, what another player did in their turn. Each has the reader's question (`ask`) and what an answer has to say to count (`right`). `node web/bench/happened.mjs --ref <commit> --out <dir>` plays each to its moment at 1280x720 and 390x844 and takes its picture. A reader sees a moment on one version only.

### What a part says

`node web/bench/evening/said.mjs --run <evening dir> --ref <commit> --out facts.jsonl` lists what the strip, the pass buttons, the signs by a name and the forecast said at every moment of recorded games that stood still; with `--moments <list.json> --out <dir> --as=-b` it takes pictures of chosen moments in another version of the page. Both versions then show the same games at the same moments, and readers answer one question about one part.

- The five rows of a phone's strip and note come from 36 moments of six games (a duel, commander, Two-Headed Giant and a boss at 390x844 and 844x390), eight readers, two of each moment and version.
- The two rows of what cost you something come from the 22 moments of the same six games at which the viewer's life or board had shrunk by another's doing since their last question, eight readers, two of each moment and version. Two more moments, a loss by the viewer's own spell, get no note on purpose and are left out.
- The row of the hand comes from eight moments with cards past the edge and four readers. Asked for it, readers found the cards without the sign too (7 of 8, by the sliver and the count of the hand); the sign makes it certain, 5 of 5 against 3 or 4.
- The question is open. "Has that already happened?" gives the answer away: with it every version of the forecast is understood alike, without it 26 % take today's for done.
- Ask for what the picture says and not for what the reader knows of the card: readers know most cards, so an ability without its words is still explained right in 83 % of readings.
- A part that a version hides at a moment stays in the count of that version.
- The same readers' shares of the older page and of the forms that stand (60 readers, 1,214 readings, most often two of each moment and version, the difference over the moments with its 95 % interval):

| Part                                            | Asked                                    | Older page | Now      | Difference      |
| ----------------------------------------------- | ---------------------------------------- | ---------- | -------- | --------------- |
| the effect beside an ability's name             | what it does, from the picture           | 11 of 44   | 30 of 44 | +43 (25 to 61)  |
| "+1 more: Merfolk Sovereign" on a wide screen   | what resolves next                       | 14 of 32   | 32 of 32 | +56 (31 to 81)  |
| "all steps", "only you" under End turn          | how far it goes, told not guessed        | 11 of 42   | 37 of 42 | +62 (43 to 81)  |
| "only you" where a team shares the turn         | may the teammate still act               | 8 of 22    | 22 of 22 | +64 (45 to 82)  |
| "Passing for you: no stop at Upkeep"            | why nothing is asked                     | 38 of 62   | 52 of 62 | +23 (5 to 40)   |
| the same in a phone's dock beside Stops         | why nothing is asked, certain            | 0 of 36    | 30 of 36 | +83 (67 to 97)  |
| "deciding", "priority" by a name                | what the sign means                      | 4 of 46    | 43 of 46 | +85 (72 to 96)  |
| "Dee:" on the top chip and in a phone's note    | whose it is                              | 58 of 72   | 70 of 72 | +17 (6 to 29)   |
| "→ Cy's Hill Giant" there                       | at what and whose                        | 34 of 40   | 40 of 40 | +15 (0 to 30)   |
| the effect in a phone's note on the stack       | what it does, read whole                 | 10 of 66   | 62 of 66 | +79 (64 to 91)  |
| "Then Merfolk Sovereign, then 2 more" there     | what resolves next                       | 3 of 36    | 32 of 36 | +81 (61 to 94)  |
| a phone's strip and note together               | sure of all four, 4 or 5 of 5            | 29 of 72   | 61 of 72 | +44 (29 to 60)  |
| the note says what cost you life or a permanent | how much and which cards                 | 4 of 44    | 40 of 44 | +82 (64 to 95)  |
| the same                                        | by what                                  | 1 of 44    | 44 of 44 | +98 (93 to 100) |
| "+2" at the edge of a hand that runs past it    | how many cards are out of sight, certain | 0 of 8     | 7 of 8   | +88 (63 to 100) |
| "→ 17" beside a life total                      | is the loss still to come                | 25 of 34   | 34 of 34 | +26 (12 to 44)  |

- Turned down: "-3 soon" (as clear, but it pushes the life total out of a narrow box), a second line under both pass buttons (no clearer than one, and two words more a flow), "No stop at Upkeep, so you pass · to be asked, press Stops" (no clearer than the short line), the controller's name before the ability on a wide screen (no clearer than the dot), "+2 wait below" (no clearer than "+2 more"), an hourglass for the word "deciding" (18 of 20; it stands where a long name or a team's chip leaves no room).

### Since your last turn

`web/bench/evening/since.mjs` shows recorded rounds of an evening in the page of any commit and takes nine pictures of each: six while the others play, three as the own turn begins. `sinceReaders.mjs` deals them to fresh readers, who say what left, what came, who attacked whom, what changed on their side and what could kill them, with `--away` from the three of their own turn alone; judges who do not know the versions mark the answers against the facts, and `score` adds them up.

```sh
node web/bench/evening/since.mjs --run <evening dir> --rounds <rounds.json> --ref <commit> --out <dir>
node web/bench/evening/sinceReaders.mjs prepare --pictures <dir> --out <dir> [--away]
```

- Readers who see every picture of a wide table miss nothing of a round (the log stands open), so that size shows a difference only for those who looked away.
- The same 16 rounds on the page before and with the recap, two readers of each: 48 % against 90 % of the facts on a phone for who looked away, 81 % against 95 % for who did not ([since.md](../research/since.md)).

### Crowded tables

`web/bench/crowded.mjs` asks what a table tells rather than where to press: 20 tables of the development page (`doing=1`, `holds=1`), each with a card looked at (hovered, or tapped on a phone) and one question ("Why is this creature 7/2?", "Whose turn is it, and who may act?"), at three sizes for two running dev servers. It writes the pictures into 12 packets in which no table comes twice, the readers' text of each packet, and `key.json` with what a right answer holds; whoever runs it judges the sentences against that. An older version needs the newer `dev/` scenes copied over its own, so that both show the same tables.

### The way to a deck

`node web/bench/deck-ways.mjs --at <web> --out <dir>` walks seven ways from an idea to a deck in a game on a server with a database and precons: a Commander deck from nothing, a precon changed, a list with faults pasted, a marked deck mended, a deck tuned after a lost game, a stored deck played, and a guest. It counts presses, keys, expert time, words, windows and scrolls, takes a picture at each station and writes what the page said where a player would stop; a way a version does not have ends there ([research/decks.md](../research/decks.md)). `flows/decks.mjs` holds the parts that need no database; its flows list every path, and a version is measured by the best it has.

Expert seconds of these parts against `stage-v238`, three plays at each size:

| Flow                                             | 1400x900     | 1280x720     | 390x844      |
| ------------------------------------------------ | ------------ | ------------ | ------------ |
| `deck-one-leader`                                | 2.3 → 2.3    | 2.3 → 2.3    | 2.0 → 2.0    |
| `deck-banned`                                    | 2.7 → 2.4    | 2.7 → 2.7    | 2.4 → 2.3    |
| `deck-copies` (three presses → one)              | 3.5 → 2.3    | 3.1 → 2.7    | 3.1 → 2.3    |
| `deck-lands` (ten presses → a number typed)      | 4.5 → 4.3    | 4.9 → 4.3    | 4.2 → 4.0    |
| `deck-from-precon`                               | no way → 4.7 | no way → 4.7 | no way → 4.5 |
| `deck-paste-closed` (pasted again → still there) | 6.9 → 5.5    | 6.9 → 5.4    | 5.8 → 4.5    |

Over the five flows both versions finish, a flow takes 0.41 s less (0.14 to 0.83) and no more questions or windows; the fall in presses is not proven over so few flows (-2.8, -6 to 0). The price: five boxes more move, since an issue that is mended leaves with its button, and the answers beside the issues add about 20 words to a marked deck.

### Which cards may be played

`web/bench/legal.mjs` draws six full boards of the development page (150 cards at most, three sizes) light and dark, with and without color, with the mark of the page and with a tried one laid over it (`legal.css`: a cyan ring that no card frame or button has, and a tab over the card's top edge). Each of eight fresh readers sees every board once and names the cards the site marks, without knowing that there are two versions; a named point inside a marked card finds it.

|                                                    | Mark of the page            | Tried                       |
| -------------------------------------------------- | --------------------------- | --------------------------- |
| Full size: found                                   | 239 of 244 (98 %, 95 to 99) | 240 of 244 (98 %, 96 to 99) |
| Full size: named without the mark                  | 6 of 245                    | 1 of 241                    |
| Full size: how sure, 1 to 5                        | 3.7                         | 4.6                         |
| Half size (`--glance`), eight other readers: found | 191 of 244 (78 %, 73 to 83) | 202 of 244 (83 %, 78 to 87) |
| Half size, with color                              | 102 of 122 (84 %)           | 106 of 122 (87 %)           |
| Half size, without color                           | 89 of 122 (73 %)            | 96 of 122 (79 %)            |

Readers find as many marked cards with both, so the page keeps its mark. They are surer with the tried one and describe it in the same words every time, and the half-size pictures lean its way without proving it: the intervals overlap. Pictures show what is found, not how soon; that takes people.

### Ranking findings

A finding weighs how often a player meets it times how bad it is. How often: 3 every turn or visit, 2 most games or evenings, 1 now and then. How bad: 3 a dead end or a wrong turn, 2 many needless steps, 1 a stumble. Each change names its measure and the value it should reach before it is built; a change that does not beat the live version is taken out.

## Controls

The runner is trusted because of two runs kept in `web/bench/results/`: a version against itself, which must come out as no different, and against `controls/worse.patch`, a version made worse on purpose, which must come out as worse with the flows it hurts named. The second proves presses, expert time and contrast; its button answers at once, so neither run shows that the response measure finds a slow version.

## Results

| Where                                  | Holds                                                                      |
| -------------------------------------- | -------------------------------------------------------------------------- |
| `web/bench/results/baseline/report.md` | the live version alone: its worst flows, every flow's numbers, the readers |
| `web/bench/results/same/report.md`     | the control against itself                                                 |
| `web/bench/results/worse/report.md`    | the control that is worse on purpose                                       |

## The flows builders do not see

Fifteen more flows, chosen the same way, live on the branch `ui56-holdout`. Whoever judges a version runs them with `--flows` from a checkout of that branch; a version that is better on the known flows and not on these was fitted to the test. Builders neither read the branch nor hear what its flows ask, only the verdict.

## Limits

- Cards are drawn without their pictures: the cloud holds none. Both versions are equal in this.
- The keyboard is played where a flow has a `-keys` twin; letters on answers (Y, N, numbers) are not.
- Windows are recognised by their role or by the names in `lib/page.mjs`; a new kind of window without a role is not counted.
- A watched table shows what the seat behind the bridge may see less its hand, so a card that only a real spectator would miss is not caught; the server's own view of a watcher is held by its tests.
