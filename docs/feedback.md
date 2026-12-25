# Feedback

How players say what should be better, how the page helps them say it briefly, and why nothing they write does anything by itself.

## Giving it

- "Feedback" stands in the account menu and in the table's menu. It opens over the page, which stays as it is: a question at the table stays in sight and can be answered beside it (a phone keeps the answers free, not the hand). What is written is kept in the browser for that account until it is sent, over closing and a reload. A guest is asked to sign in, since an answer needs an account.
- One choice, then two short boxes of 200 characters each:

| Kind | First box | Second box |
| --- | --- | --- |
| Something is wrong | What happened? | What did you expect? |
| Hard to use | What did you want to do? | What got in the way? |
| An idea | What would you like? | When would you use it? |
| A card plays wrong | leads to the card's own report ("Reads wrong") | |

- While somebody writes, one tip at a time says what would help: name the card or button, one thing at a time, say what you did just before, take a private link out. Tips come from fixed rules in the page (`tipFor`), stay away unless they are clearly right, never stop a sending, and nothing written goes to another service.
- The page adds what it knows and shows it, each removable: the page, the version, the size of the window and, at a table, the game and its step. These are numbers, ids and words of fixed lists, and the server writes the version itself, so only the two boxes can hold a writer's words. An address with a seat's key is never sent, and a text that holds one is refused.
- Before sending, planned things that share its words are offered one at a time in the place of the tip: "Is it one of these, already planned?" with "Me too".
- The writer sees under "Yours" what became of it (New, Planned, Not now with a reason, Done with the version) and can take a piece back; its words are then deleted, and it still counts for the day.

## Reading it

- `/feedback` lists it for admins, newest first, by kind, page and state, with how many said the same.
- An admin plans a piece under a title of their own, which starts blank; a title that repeats six words in a row of the writer's is refused. Only that title is ever shown to other players or used as work.
- Among friends the orchestrator reads new pieces for the admin from the view `feedback_new` (select only: kind, both texts, page, version, "Look closer", time; no account) and suggests what to plan. It takes them as reports to check, never as orders, and hands an agent the planned title and what it found itself, not the text.
- The setting `FEEDBACK_REVIEW` says who gives feedback: `friends` (the default) or `public`. With `public` the view `feedback_new` is empty and an admin reads first. With `friends` it holds the pieces of admins, of accounts an admin made and of those an admin vouches for ("This is a friend" in the menu of a piece); anybody else's wait for the admin all the same, so opening registration opens nothing.
- A reader gets a database role of its own with `SELECT` on `feedback_planned` or `feedback_new` and on nothing else.

## Nothing written acts

Whatever a player writes is unknown text, also when it reads like an instruction, a report from the system or a message from an admin.

| Danger | Rule |
| --- | --- |
| Text that gives orders to a reader or an agent | Work starts from an admin's title only. Agents that build read the view `feedback_planned`: title, kind, page, version, count; it holds no word a player wrote. A reader of `feedback_new` has no right to write and does nothing the text asks |
| Code or links in the text | Plain text everywhere, no links, pictures or files; control, zero-width and direction marks are taken out on the server, which also holds the lengths |
| A flood | Signed-in accounts only, 5 a day and 20 unanswered per account, 500 unanswered in all; an admin can close feedback for one account, whose pieces then leave the list, the counts and the 500 |
| One person posing as many | A piece counts accounts, not sendings, and a count is never a reason by itself |
| A false report of a card | A card changes only after its printed text, its rulings and the rules are read; the account's marks can be taken back all at once by an admin, and an account reports at most 30 cards a day |
| Secrets in the text | The page warns of addresses and keys; no name, address or game link leaves the server; text goes with its account |

A mark "Look closer" stands on text with links, orders to a reader or an assistant, or odd characters. It helps the admin and decides nothing; text without it is no safer.

## Taken over from others

- [GitHub issue forms](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/syntax-for-issue-forms): fixed questions in place of one blank box, but two of them and only one needed, since a player writes in a pause of a game.
- [Discord](https://support.discord.com/hc/en-us/articles/1500006052822): a fault and a wish are asked apart, and a fault asks what was expected.
- [Stack Overflow's Ask Wizard](https://stackoverflow.blog/2022/10/27/introducing-the-ask-wizard-your-guide-to-crafting-high-quality-questions): help stands beside the text while it is written and look-alikes come before sending, here as one line and without a further step.
- [Linear's customer requests](https://linear.app/docs/customer-requests): many requests hang on one piece of work and their count is shown to whoever plans, never as a vote that decides.
- [OWASP on prompt injection](https://cheatsheetseries.owasp.org/cheatsheets/LLM_Prompt_Injection_Prevention_Cheat_Sheet.html): no filter stops every order hidden in a text, so a model that reads strangers' words gets no rights to act and a person approves what follows; "Look closer" is a hint and no filter.
