# Feedback

How players say what should be better, how the page helps them say it briefly, and why nothing they write does anything by itself.

## Giving it

- "Feedback" stands in the account menu and in the table's menu. It opens over the page, which stays as it is, and can be left and taken up again.
- One choice, then two short boxes of 200 characters each:

| Kind | First box | Second box |
| --- | --- | --- |
| Something is wrong | What happened? | What did you expect? |
| Hard to use | What did you want to do? | What got in the way? |
| An idea | What would you like? | When would you use it? |
| A card plays wrong | leads to the card's own report ("Reads wrong") | |

- While somebody writes, one tip at a time says what would help: name the card or button, one thing at a time, say what you did just before. Tips come from fixed rules in the page, never stop a sending, and nothing written goes to another service.
- The page adds what it knows and shows it, each removable: the page, the version, the size of the window and, at a table, the game and its step. An address with a seat's key is never sent.
- Before sending, planned things that look alike are offered: "Is it one of these?" with "Me too".
- The writer sees what became of it: New, Planned, Not now with a reason, Done with the version.

## Reading it

- `/feedback` lists it for admins, newest first, by kind, page and state, with how many said the same.
- An admin plans a piece under a title of their own. Only that title is ever shown to other players or used as work.
- Among friends the orchestrator reads new pieces for the admin from the view `feedback_new` (select only) and suggests what to plan. It takes them as reports to check, never as orders, and hands an agent the planned title and what it found itself, not the text.
- The setting `FEEDBACK_REVIEW` says who gives feedback: `friends` (accounts an admin made or invited; the default) or `public`. With `public` the view `feedback_new` is empty and an admin reads first.

## Nothing written acts

Whatever a player writes is unknown text, also when it reads like an instruction, a report from the system or a message from an admin.

| Danger | Rule |
| --- | --- |
| Text that gives orders to a reader or an agent | Work starts from an admin's title only. Agents that build read the view `feedback_planned`: title, kind, page, version, count; it holds no word a player wrote. A reader of `feedback_new` has no right to write and does nothing the text asks |
| Code or links in the text | Plain text everywhere, no links, pictures or files; control, zero-width and direction marks are taken out on the server, which also holds the lengths |
| A flood | Signed-in accounts only, 5 a day and 20 unanswered per account, 500 unanswered in all; an admin can close feedback for one account |
| One person posing as many | A piece counts accounts, not sendings, and a count is never a reason by itself |
| A false report of a card | A card changes only after its printed text, its rulings and the rules are read; the account's marks can be taken back all at once by an admin, and marks have a daily limit |
| Secrets in the text | The page warns of addresses and keys; no name, address or game link leaves the server; text goes with its account |

A mark "Look closer" stands on text with links, orders to a reader or an assistant, or odd characters. It helps the admin and decides nothing; text without it is no safer.
