# Watching a game

What a spectator sees, how they change whose side they sit on, and how a player keeps their hand to themselves. The server's part: [server.md](server.md), Spectators.

## Sides

- A spectator sits on one player's side and changes it at any time: a press on the eye of a pod, the list of sides in the bar where a player has the pass controls, or the keys 1 to 9 for the seats and 0 for the table. The table turns to that seat as a replay does, and the choice holds through reconnects and a reload.
- A spectator starts beside the first player who shows their hand, else at the table.
- From a player's side the spectator sees what that player sees: the hand and the cards only that player knows. The table's side shows public information only and is always there.
- The bar says it in words: "Watching from Bo's side", "You see Bo's hand." The hand carries Bo's name, the turn is "Bo's turn" and the log tells every player by name.
- "You" is nobody for a spectator, also on a side: the table, the log and the forecast name the players, and there are no stops, no Commands tab, no "Passing for you" and no tour (`useViewerSeat`).
- A player who is out, with their whole team, has the same bar in place of their controls: "You are out of the game" and the sides of those who still play.
  - They start on their own side with nobody's hand, and the server moves them only once they are out.
  - They stay the player they were in the chat, the result and Play again, and the one they sit beside is told as with any spectator.
  - The rewind of a take-back or a go-back never reaches past the loss of a player, so nobody who has seen a hand plays on.
- A spectator sees no question's options, no forecast and nothing a player has not yet done; they see that a player is choosing, as everybody does.

## A hand kept to oneself

- Each player says whether spectators see their hand: "Spectators see my hand", on unless changed. It is a setting of the account, which each new game starts with, a switch in the lobby (under the invite, on a phone under the deck), and one in the game (the eye and the table menu). A switch in a game changes that game only and survives a restart; a guest has these alone.
- The first time somebody who may see hands watches a game, a notice stands beside the hand, on the free part of the controls' head line: "Gina can see your hand", with Hide and a cross to close it. It covers nothing, moves nothing, gives way to a question on a phone, upright or on its side, and stays until it is answered or the game ends.
- While somebody watches, an eye with their number stands in the top bar, struck through once the hand is hidden. A press names each watcher with the side they watch from and holds the switch. It is not beside the hand: at 1280 and 390 px a full hand leaves no room there.
- Hiding works at once, also for a batch already on its way. A spectator on that side stays there and sees card backs and "Bo keeps their hand hidden".
- The one who hides decides for the cards they own or control everywhere: a card of theirs that another player has looked at, or a teammate shares, is hidden from spectators on that other side too. What the whole table knows stays public.
- Spectators are told who hides; the other players are not.
- A bot's hand is always shown.

## Who may see hands

- The server decides and projects: a card a spectator may not see is never sent. `Viewer::spectator(seats, side, keeping)` is the one rule; events and snapshots both go through it.
- An account that holds a seat in the game, or held one, sees the table's side only while the game runs, on every connection and after a restart. An account that opens a seat's link counts as one that held it.
- Someone who plays as a guest and watches through an account of their own cannot be told apart from a stranger. Players therefore see who is watching, by name and side, and can hide.
- One list says who watches (`Spectators`), for players and spectators: a name, the side, the account's number in the chat and whether the account has sat beside a player. The talk reads the last from the same place ([chat.md](chat.md)). An account with several pages has one number and one name in it.

## Taken from others

| Where | What is taken over | Why |
|---|---|---|
| Hearthstone | A spectator sits beside a player and sees that hand; the player can list who watches and end it | The game is followed through a player's choices; the player keeps the say |
| Cockatrice | "Spectators can see hands" is a choice of the game's maker there; here it is each player's own | A hand belongs to the one who holds it, and a friend may decide differently |
| Board Game Arena | A place that shows public information only always exists | It is safe for anyone, a former player included |
| Poker streams | Hole cards are shown with a delay; here watchers are named instead | Friends watch live and talk, so a delay would cost more than it protects |
| MTG Arena | It has no spectators; the table, its words and the card backs are the ones players know | Nothing new to learn but the side |

## Cost

Each side somebody watches is projected once for each batch, however many sit there; a side nobody watches costs nothing.
