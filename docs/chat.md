# Talk at the table

What players and spectators can say to each other during a game, and the rules that keep it from getting in the way.

## Who speaks

- Players and spectators share one chat, in the lobby and at the table. A spectator's line carries the account's name and the mark "watching".
- A spectator may see hands ([watching.md](watching.md)), so a line or a reaction of theirs could give something away: the mark says "watching, sees hands" while any hand is shown to them, and each player can hide their hand.
- Each player can hide what spectators write and react with, and mute one person; it is their own setting and nobody is told.
- The server keeps the last 100 lines of a running game in memory, so whoever joins or reconnects reads them. Nothing said is written to the database.

## What a line holds

| Part | Rule |
| --- | --- |
| Text | At most 500 characters, shown as text and never as HTML |
| `:name:` | An emoji by its short name; a list opens after `:` and two letters. The mana symbols and the table's own marks are in the same list |
| `@name` | A player or spectator at this table; a list opens after `@`. The server resolves the names, so a client is told by seat or watcher and not by words |
| GIF | One per line, by the id and address its service gave; only addresses on that service's hosts pass |
| Reactions | Any line takes emoji reactions; a second press takes one's own away |

## Being called

A line with `@name` stands out for the one it names: a sound, a bubble that stays until it is seen and, while the page is in the background, the name in the window's title. Nobody else is disturbed. It says nothing about whose turn it is or who can act.

## Reactions to the table

- A small set stands one press away for players and spectators; it rises beside the sender's pod, a spectator's from the edge of the table. A reaction made while a spell or an attack is in the air belongs to it and rises there.
- It never covers a question, a card one can press or a life total, moves nothing, and is still under `prefers-reduced-motion`.

## Speech bubbles

While the chat is closed a new line shows as a short bubble at the sender's pod, at most two lines and one per player, so nobody has to open the chat to notice it.

## Limits

The server takes at most 5 lines and 10 reactions in 5 seconds from one person and answers the next with a reason only they see.

## GIFs

- GIFs come from KLIPY. Its rules ask that searches and pictures are loaded by the visitor's own browser and are not kept by a website, and that its name stands in the search box ("Search KLIPY").
- Without a key in the server's settings the button is not there and nothing is loaded from outside.
- The strictest content filter is always on. No account, name or game is sent with a search.
- Each person chooses whether GIFs show at once, on a press or not at all, since showing one tells KLIPY their address.
