# Talk at the table

What players and spectators can say to each other during a game, and the rules that keep it from getting in the way.

## Taken over from others

- Discord and Slack: `:` and `@` open a list while typing, and a reaction is a small counted button under the line, because one press says "seen" without a new line that pushes the talk away.
- Lichess keeps spectators and players in two rooms so that nobody helps a player. Here friends share one room, so every spectator's line is marked and a player can hide them all.
- Hearthstone and MTG Arena: a small set of emotes one press away, by the sender's portrait. Players dislike taunts sent over and over and a mute that ends with the match, so the set holds no taunt, the server counts, and a mute stays until it is taken back.
- Twitch: a crowd's reactions rise at the edge and are gone, because a list of them cannot be read. Here they are drawn beside the table and never in it.
- Board Game Arena: the talk stands beside the game and not over it. A chat that hides the board is closed and then missed, so a closed chat still shows a new line for a moment.

## Who speaks

- Players and spectators share one chat, in the lobby, at the table and on the watch page. A spectator's line carries the account's name and the mark "watching"; a player's name has the colour of their seat.
- In the lobby the chat is one row with the newest line beside Ready, which opens the chat over the page: it stays in sight however many seats the game has. The same row stands on the result page over the ways on, for players and watchers of a game with other people.
- A spectator may see hands ([watching.md](watching.md)), so a line or a reaction of theirs could give something away: the mark says "watching, sees hands" from the moment they sit beside a player on. It stays when they move, leave and come again or the player hides the hand, since they have seen it, and it stands beside a player who hides as well, so nobody learns from it who does.
- Each player can hide what spectators write and react with, and mute one person; it is their own setting and nobody is told.
- The server keeps the last 100 lines of a running game in memory, so whoever joins or reconnects reads them. Nothing said is written to the database.

## What a line holds

| Part | Rule |
| --- | --- |
| Text | At most 500 characters, shown as text and never as HTML |
| `:name:` | An emoji by its short name; a list opens after `:` and two letters, and the smiley in the box opens all of them by group. It becomes the emoji itself in the box, so an older page shows it. The mana symbols and the tap marks are in the same list (`:w:`, `:tap:`) and travel in their printed form (`{W}`) |
| `[[Card Name]]` | The card's name, with its preview while the reader sees a card of that name |
| `@name` | A player or spectator at this table; a list opens after `@`. The server resolves the names: the longest that fits, in any case, with spaces. Of two people with one name the one picked from the list is called, both when it was typed |
| GIF | A line of its own, by the id and address its service gave |
| Reactions | Any line takes emoji reactions, 12 kinds at most; a second press takes one's own away |

## Being called

A line with `@name` stands out for the one it names: a sound, a bubble that stays until it is seen and, while the page is in the background, the name in the window's title. Nobody else is disturbed. The sound follows the settings of the sounds. A call that comes while the page is away counts when it returns.

Somebody who left is not called. A bot is marked like a person and does nothing with it, so a call tells nobody who is one. It says nothing about whose turn it is or who can act.

## Reactions to the table

- A smiley in the top bar opens a set of eight without a taunt, for players and spectators. While a spell waits it says what it is about ("React to Lightning Bolt"), and the settings of the talk are the last button of the set. On a phone what is in effect, the house rules or the eye of who watches takes the place of the help in the bar, not of the smiley; only where two of them stand there is it over the lines of the Chat tab, in words.
- A reaction stands for three and a half seconds on the free end of the sender's name row, ringed in the colour of their seat, and goes. One made while something waits on the stack also stands on that spell's picture. An attack has no place of its own, since its arrows and cards are what a player reads then.
- A spectator's stands with their name in the free part of the top bar; where there is none, as on a phone, only the one on the spell shows.
- One made while the game runs is kept for the replay, which shows it again at its place ([replays.md](replays.md), Reactions).
- Four of one sender and 24 in all stand at once; the oldest goes first. They are drawn outside of React, so a burst redraws nothing.
- It never covers a question, a card one can press, a pile or a life total, lets every press through, moves nothing, and is still under `prefers-reduced-motion`.

## Speech bubbles

While the chat is closed a new line shows over the sender's own name up to the first figure beside it: one line, or two where the pod has the height, and one bubble per person, for four to nine seconds. The name is in the bubble, so nothing is lost under it. On a phone, whose names are short, a line that would be cut stands on the free part of the reader's own pod instead, right over the hand they think about. Where there is no room there is none, and the count on the chat's button says it. A bubble that calls the reader is ringed, stays until the chat is opened and opens it by a press.

## Settings

Behind the smiley of the top bar, and on the settings page: spectators' talk and reactions, reactions at the table, new messages at the table, and a mute for each person here. The smiley at the end of a line mutes who said it, in the lobby too. A mute goes by the name and stays until it is taken back. All of it is kept in the browser and told to nobody.

## Limits

The server takes at most 5 lines and 10 reactions in 5 seconds from one person, 30 reactions from all spectators together, and answers the next with a reason only they see, above the box; the line returns to the box if nothing new is written there.

## GIFs

- GIFs come from KLIPY. Its rules ask that searches and pictures are loaded by the visitor's own browser from the addresses it gave, that a website keeps no copy, that results stay in their order in a grid of their own, and that the search box reads "Search KLIPY".
- `KLIPY_KEY` on the server reaches every page with the chat. Without it there is no button, the server refuses a GIF, and nothing is loaded from outside. With it no results are asked for until somebody opens the GIFs.
- A press on a GIF sends it as a line of its own, and the page tells KLIPY which one was used.
- A request holds the words, the key, the strictest content filter and a number KLIPY wants for a person: here it is new with every page and stands for nobody. No account, name or game goes along, nor the address of the page.
- Server and page take only `https` addresses of pictures on `static.klipy.com`, without a query (`talk/gif.rs`, `gif/klipy.ts`).
- Each person chooses whether GIFs show at once, on a press or not at all, since showing one tells KLIPY their address. Who asks for less motion gets a press.
- On a phone the search takes the place of the message box, so the results have room above the keyboard.
- A key counts its requests by the hour for all players together (`x-ratelimit-limit`, 100 for one in testing). An answer is kept in the page's memory, so the same words are asked once a page. At the limit (HTTP 429) the page asks nothing for a minute and says so in a sentence; the reader's own GIFs go on.

### Favourites and the last used

| | Favourites | Last used |
| --- | --- | --- |
| Whose | the account's, on every device; a guest's in the browser | the browser's, apart for each account |
| How many | 200 | 12 |
| Where shown | first in the picker | first in the row over the emoji |

- The star in the corner of a GIF keeps it and takes it back: in the results, on the reader's own and on a line of the chat. It is a button of its own, 44 px under a finger, and sends nothing. With a mouse it shows on hover and focus. A favourite whose star is taken keeps its place until the picker opens again, so nothing moves under the pointer.
- On a phone the open emoji take your board as well as the opponents', never the hand or the answers, so whole rows show; in a low window the row of GIFs and the emoji scroll as one.
- The row over the emoji holds the last used and then the favourites, so a known GIF takes two presses: the smiley and the GIF. Four readers of three forms all chose the row over a GIF button in the message box and over a button alone. Without it the way is four presses and the typing of a word.
- The picker opens on the favourites and the last used and asks for nothing; "Show what is popular" asks. With none of one's own it opens on what is popular. The search finds one's own by name in a row over the results, which stay whole and in their order.
- What is kept is the name, the title, the addresses and the size of a picture, never the picture. The server takes the addresses a line may have and shows them to nobody else; deleting the account deletes them.
- A picture that does not load shows its GIF as gone, with a cross that takes it away. Where several fail and none loads, the service is kept from this browser and no GIF is called gone.
- Who sees GIFs on a press or asks for less motion gets names, in the row and in the picker, and a button that loads the pictures. Who hides GIFs gets names alone, is asked before anything popular loads, and what they send is not told to KLIPY.
