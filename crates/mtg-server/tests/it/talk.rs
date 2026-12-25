//! Goal: players and spectators share one chat, in the lobby and in the game: everybody hears a line under its speaker's name, whoever joins reads the latest hundred, an account that watches is one person however many pages it has, the list of who watches is true also when sending it finds one of them gone, a line of one who sees or has seen a hand is marked, two of one name are two, the limit stops one person and tells them alone, and a line moves nothing in the game.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use common::{Client, game_id, poke, roomy, seat, silent, start_table, table_setup};
use mtg_protocol::chat::{
    ChatGif, ChatLine, ChatRefusal, ChatWho, KEPT_CHAT_LINES, MAX_CHAT_CHARS, MAX_LINE_EMOJI,
};
use mtg_protocol::{ClientMessage, ServerMessage, WatchSide, WatcherView};
use mtg_server::talk::{
    LIMIT_WINDOW, LINES_AT_ONCE, REACTIONS_AT_ONCE, Talk, WATCHERS_REACTIONS_AT_ONCE,
};
use mtg_server::{GameConfig, GameHandle, MemoryStore, UserId, WatchId, Watcher, spawn_game_with};
use rstest::rstest;
use uuid::Uuid;

fn game(players: usize) -> GameHandle {
    let setup = table_setup(players, 3);
    spawn_game_with(game_id(1), setup, MemoryStore::new(), roomy()).unwrap()
}

fn say(text: &str) -> ClientMessage {
    ClientMessage::Chat {
        text: text.into(),
        calls: vec![],
    }
}

fn account(n: u128, name: &str) -> Watcher {
    Watcher {
        user: Some(UserId(Uuid::from_u128(n))),
        name: name.into(),
        table_only: false,
    }
}

/// A page of a spectator.
struct Page {
    id: WatchId,
    who: Watcher,
    client: Client,
}

impl Page {
    /// Watches as `who` from the table's side and returns the page with the chat and the list it was shown first.
    async fn open(
        handle: &GameHandle,
        who: Watcher,
    ) -> (Page, Vec<ChatLine>, Vec<WatcherView>, u32) {
        let (id, inbox) = handle
            .watch_as(who.clone(), Some(WatchSide::Table))
            .await
            .unwrap();
        handle.status().await.unwrap();
        let mut client = Client {
            seat: seat(9),
            inbox,
        };
        let (mut room, mut list) = (None, None);
        for message in client.drain() {
            match message {
                ServerMessage::ChatRoom { lines, you, .. } => room = Some((lines, you)),
                ServerMessage::Spectators { watchers, .. } => list = Some(watchers),
                _ => {}
            }
        }
        let (lines, you) = room.expect("a watcher is shown the chat");
        let you = you.expect("a watcher is told their number");
        let watchers = list.expect("a watcher is told who watches");
        (Page { id, who, client }, lines, watchers, you)
    }

    async fn say(&self, handle: &GameHandle, text: &str) {
        let talk = Talk::Line {
            text: text.into(),
            calls: vec![],
        };
        handle
            .watcher_says(self.who.user.unwrap(), talk)
            .await
            .unwrap();
        handle.status().await.unwrap();
    }
}

fn lines_of(messages: &[ServerMessage]) -> Vec<ChatLine> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Chat(line) => Some(line.clone()),
            _ => None,
        })
        .collect()
}

#[rstest]
#[case(2)]
#[case(4)]
#[tokio::test]
async fn players_and_spectators_hear_each_other_under_their_names(#[case] players: usize) {
    let handle = game(players);
    let (mut clients, _) = start_table(&handle, players).await;
    let (mut eve, _, _, eve_is) = Page::open(&handle, account(1, "Eve")).await;
    let (mut other, _, watchers, other_is) = Page::open(&handle, account(2, "Eve")).await;
    assert_ne!(eve_is, other_is, "two people of one name are two");
    assert_eq!(watchers.len(), 2);
    let before = handle.status().await.unwrap();

    let heard = poke(&handle, &mut clients, 1, say("hello")).await;
    eve.say(&handle, "hi\nthere").await;
    let mut all: Vec<Vec<ChatLine>> = heard.iter().map(|got| lines_of(got)).collect();
    for (lines, client) in all.iter_mut().zip(&mut clients) {
        lines.extend(lines_of(&client.drain()));
    }
    all.push(lines_of(&eve.client.drain()));
    all.push(lines_of(&other.client.drain()));
    for lines in &all {
        assert_eq!(lines, &all[0], "everybody hears the same");
    }
    let [first, second] = all[0].as_slice() else {
        panic!("two lines were said: {:?}", all[0]);
    };
    assert_eq!(
        (first.from, first.by.who, first.by.name.as_str()),
        (seat(1), ChatWho::Seat(seat(1)), "Seat 2")
    );
    assert_eq!(
        (second.from, second.by.who, second.by.name.as_str()),
        (seat(players), ChatWho::Watcher(eve_is), "Eve")
    );
    assert_eq!(second.text, "hi there");
    assert!(first.line < second.line);
    let after = handle.status().await.unwrap();
    assert_eq!(
        (after.events, after.state_hash, after.waiting_on),
        (before.events, before.state_hash, before.waiting_on)
    );
}

/// The lists of who watches that `client` was sent, by the numbers of the accounts.
fn lists(client: &mut Client) -> Vec<Vec<Option<u32>>> {
    let messages = client.drain().into_iter();
    messages
        .filter_map(|message| match message {
            ServerMessage::Spectators { watchers, .. } => {
                Some(watchers.into_iter().map(|watcher| watcher.number).collect())
            }
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn two_pages_of_one_account_are_one_person_under_one_name() {
    let handle = game(2);
    let (mut clients, _) = start_table(&handle, 2).await;
    clients[0].drain();
    let (mut eve, _, _, first) = Page::open(&handle, account(1, "Eve")).await;
    let (again, _, watchers, second) = Page::open(&handle, account(1, "Eva")).await;
    assert_eq!(first, second, "one account is one person");
    let names: Vec<_> = watchers
        .iter()
        .map(|w| (w.number, w.name.as_str()))
        .collect();
    assert_eq!(names, [(Some(first), "Eva"); 2], "the name they have now");
    eve.say(&handle, "hi").await;
    assert_eq!(lines_of(&eve.client.drain())[0].by.name, "Eva");
    let one = Some(first);
    assert_eq!(lists(&mut clients[0]), [vec![one], vec![one, one]]);
    let watching = |message: &ServerMessage| match message {
        ServerMessage::Spectators { watchers, .. } => Some(watchers.len()),
        _ => None,
    };
    // The next list comes once the game has noticed that a page went.
    drop(eve);
    assert_eq!(clients[0].until(watching).await, 1);
    drop(again);
    assert_eq!(clients[0].until(watching).await, 0);
}

#[rstest]
#[case(2)]
#[case(4)]
#[tokio::test]
async fn a_spectator_the_list_itself_finds_gone_is_off_the_list_at_once(#[case] players: usize) {
    let config = GameConfig {
        seat_queue: 48,
        ..roomy()
    };
    let setup = table_setup(players, 3);
    let handle = spawn_game_with(game_id(1), setup, MemoryStore::new(), config).unwrap();
    let (mut clients, _) = start_table(&handle, players).await;
    // Reads nothing more, so one of the lists that follow is the one its queue has no room for.
    let (lazy, _, _, number) = Page::open(&handle, account(1, "Lazy")).await;
    let mut pages = Vec::new();
    for n in 2..100 {
        pages.push(Page::open(&handle, account(n, "Eve")).await.0);
        for page in &mut pages {
            page.client.drain();
        }
        let told: Vec<_> = clients.iter_mut().map(lists).collect();
        let here = !lazy.client.inbox.is_closed();
        for lists in &told {
            let last = lists.last().unwrap();
            assert_eq!(last.contains(&Some(number)), here, "with {n} who watch");
        }
        if !here {
            return;
        }
    }
    panic!("the spectator who reads nothing is still sent everything");
}

/// Whether the table is told that the next line of `page`, and the list, come from somebody who sees hands.
async fn marked(handle: &GameHandle, page: &mut Page, reader: &mut Client) -> (bool, bool) {
    page.say(handle, "a line").await;
    let read = reader.drain();
    let line = lines_of(&read).pop().unwrap();
    let (fresh, _, list, _) = Page::open(handle, account(50, "Late")).await;
    drop(fresh);
    let listed = list.iter().find(|w| w.name == page.who.name).unwrap();
    reader.drain();
    (line.by.sees_hands, listed.sees_hands)
}

#[rstest]
#[case::beside_one_who_shows(false)]
#[case::beside_one_who_hides(true)]
#[tokio::test]
async fn who_has_sat_beside_a_player_is_marked_from_then_on(#[case] hides: bool) {
    let handle = game(2);
    let (mut clients, _) = start_table(&handle, 2).await;
    if hides {
        clients[1]
            .say(&handle, ClientMessage::HideHand { on: true })
            .await;
    }
    let (mut eve, _, _, number) = Page::open(&handle, account(1, "Eve")).await;
    let reader = &mut clients[0];
    assert_eq!(marked(&handle, &mut eve, reader).await, (false, false));
    let beside = WatchSide::Player(seat(1));
    handle.watch_from(eve.id, beside).await.unwrap();
    // The same beside a player who hides: the mark must not tell the table who does.
    assert_eq!(marked(&handle, &mut eve, reader).await, (true, true));
    // Hidden in the moment of writing, back at the table, and gone and come again: the hand was seen.
    let hide = ClientMessage::HideHand { on: !hides };
    handle.send(seat(1), hide).await.unwrap();
    assert_eq!(marked(&handle, &mut eve, reader).await, (true, true));
    handle.watch_from(eve.id, WatchSide::Table).await.unwrap();
    assert_eq!(marked(&handle, &mut eve, reader).await, (true, true));
    drop(eve);
    let (mut back, _, _, same) = Page::open(&handle, account(1, "Eve")).await;
    assert_eq!(same, number);
    assert_eq!(marked(&handle, &mut back, reader).await, (true, true));
    // A reaction carries the same mark, and another account has its own.
    let talk = Talk::ToTable {
        emoji: "👍".into(),
        about: None,
    };
    handle
        .watcher_says(back.who.user.unwrap(), talk)
        .await
        .unwrap();
    handle.status().await.unwrap();
    assert!(reader.drain().iter().any(|message| matches!(
        message,
        ServerMessage::TableReacted { by, .. } if by.sees_hands
    )));
    let (mut hal, ..) = Page::open(&handle, account(2, "Hal")).await;
    assert_eq!(marked(&handle, &mut hal, reader).await, (false, false));
}

/// Says `count` lines from different seats and accounts, which no one limit stops.
async fn many_lines(handle: &GameHandle, count: usize) {
    for n in 0..count {
        let who = account(100 + (n / LINES_AT_ONCE) as u128, "Crowd");
        if n % LINES_AT_ONCE == 0 {
            handle.watch_as(who.clone(), None).await.unwrap();
        }
        let talk = Talk::Line {
            text: n.to_string(),
            calls: vec![],
        };
        handle.watcher_says(who.user.unwrap(), talk).await.unwrap();
    }
}

#[rstest]
#[case::a_few(7)]
#[case::more_than_are_kept(KEPT_CHAT_LINES + 12)]
#[tokio::test]
async fn whoever_joins_reads_the_latest_lines(#[case] said: usize) {
    let handle = game(2);
    start_table(&handle, 2).await;
    many_lines(&handle, said).await;
    let expected: Vec<String> = (said.saturating_sub(KEPT_CHAT_LINES)..said)
        .map(|n| n.to_string())
        .collect();
    let (_, lines, _, _) = Page::open(&handle, account(1, "Eve")).await;
    let texts: Vec<String> = lines.into_iter().map(|line| line.text).collect();
    assert_eq!(texts, expected);
    let mut back = Client::join(&handle, 0).await;
    let lines = back
        .until(|message| match message {
            ServerMessage::ChatRoom { lines, you, .. } => {
                assert_eq!(*you, None);
                Some(lines.len())
            }
            _ => None,
        })
        .await;
    assert_eq!(lines, expected.len());
}

#[tokio::test]
async fn the_lobby_keeps_its_lines_and_a_quiet_one_says_nothing() {
    let handle = game(3);
    let mut clients = vec![Client::join(&handle, 0).await];
    assert!(
        clients[0]
            .drain()
            .iter()
            .all(|message| !matches!(message, ServerMessage::ChatRoom { .. }))
    );
    poke(&handle, &mut clients, 0, say("anyone?")).await;
    let mut late = Client::join(&handle, 1).await;
    let texts = late
        .until(|message| match message {
            ServerMessage::ChatRoom { lines, .. } => Some(
                lines
                    .iter()
                    .map(|line| line.text.clone())
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .await;
    assert_eq!(texts, ["anyone?"]);
}

#[rstest]
#[case::a_player(false)]
#[case::a_spectator(true)]
#[tokio::test]
async fn too_many_lines_are_refused_to_their_sender_alone(#[case] watches: bool) {
    let handle = game(2);
    let (mut clients, _) = start_table(&handle, 2).await;
    let (mut eve, ..) = Page::open(&handle, account(1, "Eve")).await;
    let (mut other, ..) = Page::open(&handle, account(2, "Cy")).await;
    for client in clients
        .iter_mut()
        .chain([&mut eve.client, &mut other.client])
    {
        client.drain();
    }
    for n in 0..=LINES_AT_ONCE {
        if watches {
            eve.say(&handle, &n.to_string()).await;
        } else {
            clients[0].say(&handle, say(&n.to_string())).await;
        }
    }
    handle.status().await.unwrap();
    let mut heard: Vec<Vec<ServerMessage>> = clients.iter_mut().map(Client::drain).collect();
    heard.push(eve.client.drain());
    heard.push(other.client.drain());
    let speaker = if watches { 2 } else { 0 };
    for (at, messages) in heard.iter().enumerate() {
        assert_eq!(lines_of(messages).len(), LINES_AT_ONCE);
        let refused: Vec<&ServerMessage> = messages
            .iter()
            .filter(|message| matches!(message, ServerMessage::ChatRefused { .. }))
            .collect();
        if at == speaker {
            let [
                ServerMessage::ChatRefused {
                    reason: ChatRefusal::TooManyLines { wait_ms },
                },
            ] = refused.as_slice()
            else {
                panic!("the speaker is told why: {refused:?}");
            };
            assert!(u128::from(*wait_ms) <= LIMIT_WINDOW.as_millis());
        } else {
            assert!(refused.is_empty(), "nobody else is told");
        }
    }
}

#[rstest]
#[case::empty("  \n ", false)]
#[case::longest(&"é".repeat(MAX_CHAT_CHARS), false)]
#[case::too_long(&"é".repeat(MAX_CHAT_CHARS + 1), true)]
#[tokio::test]
async fn a_line_is_taken_ignored_or_refused_by_its_text(#[case] text: &str, #[case] refused: bool) {
    let handle = game(2);
    let mut clients = vec![
        Client::join(&handle, 0).await,
        Client::join(&handle, 1).await,
    ];
    let heard = poke(&handle, &mut clients, 0, say(text)).await;
    if text.trim().is_empty() {
        for messages in &heard {
            silent(messages);
        }
    } else if refused {
        assert!(matches!(
            heard[0].as_slice(),
            [ServerMessage::ChatRefused {
                reason: ChatRefusal::TooLong
            }]
        ));
        silent(&heard[1]);
    } else {
        assert_eq!(lines_of(&heard[1])[0].text, text);
    }
}

#[tokio::test]
async fn an_account_that_never_came_is_not_heard() {
    let handle = game(2);
    let (mut clients, _) = start_table(&handle, 2).await;
    clients[0].drain();
    let talk = Talk::Line {
        text: "boo".into(),
        calls: vec![],
    };
    handle.watcher_says(UserId::random(), talk).await.unwrap();
    handle.status().await.unwrap();
    assert_eq!(lines_of(&clients[0].drain()), []);
}

#[rstest]
#[case::a_player("@Seat 1 look", &[], &[ChatWho::Seat(seat(0))])]
#[case::a_watcher("hey @mira", &[], &[ChatWho::Watcher(0)])]
#[case::two_of_one_name("@Sam", &[], &[ChatWho::Watcher(1), ChatWho::Watcher(2)])]
#[case::the_one_picked("@Sam", &[ChatWho::Watcher(2)], &[ChatWho::Watcher(2)])]
#[case::a_watcher_who_left("@Gone", &[], &[])]
#[case::a_pick_the_text_does_not_name("hello", &[ChatWho::Watcher(0)], &[])]
#[case::oneself("@Seat 2", &[], &[])]
#[tokio::test(start_paused = true)]
async fn a_line_says_whom_it_calls(
    #[case] text: &str,
    #[case] picked: &[ChatWho],
    #[case] expected: &[ChatWho],
) {
    let handle = game(2);
    let (mut clients, _) = start_table(&handle, 2).await;
    let mut pages = Vec::new();
    for (n, name) in [(1, "Mira"), (2, "Sam"), (3, "Sam"), (4, "Gone")] {
        pages.push(Page::open(&handle, account(n, name)).await.0);
    }
    drop(pages.pop());
    let line = ClientMessage::Chat {
        text: text.into(),
        calls: picked.to_vec(),
    };
    let heard = lines_of(&poke(&handle, &mut clients, 1, line).await[0]);
    let called: Vec<ChatWho> = heard[0].calls.iter().map(|person| person.who).collect();
    assert_eq!(called, expected);
}

/// What somebody does to the reactions of a line: who, the emoji, and on or off.
type Press = (usize, &'static str, bool);

/// The reactions a client was last told of `line`, as emoji and names.
fn reactions_of(messages: &[ServerMessage], number: u64) -> Option<Vec<(String, Vec<String>)>> {
    messages.iter().rev().find_map(|message| match message {
        ServerMessage::ChatReacted { line, reactions } if *line == number => Some(
            reactions
                .iter()
                .map(|r| {
                    let names = r.by.iter().map(|person| person.name.clone());
                    (r.emoji.clone(), names.collect())
                })
                .collect(),
        ),
        _ => None,
    })
}

#[rstest]
#[case::two_agree(&[(0, "👍", true), (1, "👍", true)], &[("👍", "Seat 1+Seat 2")], 2)]
#[case::twice_is_once(&[(0, "👍", true), (0, "👍", true)], &[("👍", "Seat 1")], 1)]
#[case::taken_back(&[(0, "👍", true), (1, "🎉", true), (0, "👍", false)], &[("🎉", "Seat 2")], 3)]
#[case::not_anothers(&[(0, "👍", true), (1, "👍", false)], &[("👍", "Seat 1")], 1)]
#[case::no_words(&[(0, "👍", true), (0, "no", true), (0, "", true)], &[("👍", "Seat 1")], 1)]
#[tokio::test(start_paused = true)]
async fn a_line_carries_who_reacted(
    #[case] presses: &[Press],
    #[case] expected: &[(&str, &str)],
    #[case] told: usize,
) {
    let handle = game(2);
    let (mut clients, _) = start_table(&handle, 2).await;
    let line = lines_of(&poke(&handle, &mut clients, 0, say("hi")).await[1])[0].line;
    let mut heard = Vec::new();
    for &(who, emoji, on) in presses {
        let press = ClientMessage::ChatReact {
            line,
            emoji: emoji.into(),
            on,
        };
        heard.extend(poke(&handle, &mut clients, who, press).await.remove(1));
    }
    let expected: Vec<(String, Vec<String>)> = expected
        .iter()
        .map(|(emoji, names)| {
            let names = names.split('+').map(str::to_owned);
            ((*emoji).to_owned(), names.collect())
        })
        .collect();
    assert_eq!(reactions_of(&heard, line), Some(expected.clone()));
    assert_eq!(heard.len(), told, "nothing is told when nothing changes");
    // Whoever joins later sees the same.
    let (_, lines, _, _) = Page::open(&handle, account(1, "Eve")).await;
    let shown: Vec<&str> = lines[0]
        .reactions
        .iter()
        .map(|r| r.emoji.as_str())
        .collect();
    let wanted: Vec<&str> = expected.iter().map(|(emoji, _)| emoji.as_str()).collect();
    assert_eq!(shown, wanted);
}

#[rstest]
#[case::a_player(None)]
#[case::a_spectator(Some("Eve"))]
#[tokio::test(start_paused = true)]
async fn a_reaction_to_the_table_reaches_everybody_and_names_only_the_stack(
    #[case] watcher: Option<&str>,
) {
    let handle = game(2);
    let (mut clients, _) = start_table(&handle, 2).await;
    let before = handle.status().await.unwrap();
    // No object is on the stack yet, so none may be named.
    let about = Some(mtg_core::ids::ObjectId(1));
    let emoji = "😮".to_owned();
    if let Some(name) = watcher {
        let page = Page::open(&handle, account(1, name)).await.0;
        let talk = Talk::ToTable { emoji, about };
        handle
            .watcher_says(page.who.user.unwrap(), talk)
            .await
            .unwrap();
        handle.status().await.unwrap();
    } else {
        let message = ClientMessage::TableReact { emoji, about };
        handle.send(seat(0), message).await.unwrap();
    }
    let after = handle.status().await.unwrap();
    for client in &mut clients {
        let got = client.drain();
        let shown = got.iter().find_map(|message| match message {
            ServerMessage::TableReacted { emoji, by, about } => {
                Some((emoji.as_str(), by.name.as_str(), *about))
            }
            _ => None,
        });
        assert_eq!(shown, Some(("😮", watcher.unwrap_or("Seat 1"), None)));
    }
    assert_eq!(after.state_hash, before.state_hash);
    assert_eq!(after.events, before.events);
}

#[tokio::test(start_paused = true)]
async fn a_burst_of_reactions_is_capped_for_each_person_and_for_the_crowd() {
    let handle = game(2);
    let (mut clients, _) = start_table(&handle, 2).await;
    let mut pages = Vec::new();
    for n in 0..5 {
        pages.push(Page::open(&handle, account(n, &format!("W{n}"))).await.0);
    }
    let react = || Talk::ToTable {
        emoji: "🎉".into(),
        about: None,
    };
    let mut from_watchers = 0;
    for page in &mut pages {
        clients[0].drain();
        page.client.drain();
        for _ in 0..REACTIONS_AT_ONCE + 3 {
            handle
                .watcher_says(page.who.user.unwrap(), react())
                .await
                .unwrap();
            handle.status().await.unwrap();
            from_watchers += clients[0]
                .drain()
                .iter()
                .filter(|m| matches!(m, ServerMessage::TableReacted { .. }))
                .count();
        }
        let refused = page.client.drain().iter().any(|message| {
            matches!(
                message,
                ServerMessage::ChatRefused {
                    reason: ChatRefusal::TooManyReactions { .. }
                }
            )
        });
        assert!(refused, "the one who sends too many is told");
    }
    assert_eq!(from_watchers, WATCHERS_REACTIONS_AT_ONCE);
    // The crowd's limit is not the players'.
    let mine = ClientMessage::TableReact {
        emoji: "🎉".into(),
        about: None,
    };
    let heard = poke(&handle, &mut clients, 1, mine.clone()).await;
    assert!(matches!(
        heard[0].as_slice(),
        [ServerMessage::TableReacted { .. }]
    ));
    tokio::time::advance(LIMIT_WINDOW).await;
    pages[4].client.drain();
    clients[0].drain();
    pages[4].say(&handle, "still here").await;
    handle
        .watcher_says(pages[4].who.user.unwrap(), react())
        .await
        .unwrap();
    handle.status().await.unwrap();
    assert!(
        clients[0]
            .drain()
            .iter()
            .any(|m| matches!(m, ServerMessage::TableReacted { .. }))
    );
}

#[tokio::test(start_paused = true)]
async fn a_line_takes_only_so_many_different_emoji() {
    let handle = game(2);
    let (mut clients, _) = start_table(&handle, 2).await;
    let line = lines_of(&poke(&handle, &mut clients, 0, say("hi")).await[1])[0].line;
    let press = |n: u32| ClientMessage::ChatReact {
        line,
        emoji: char::from_u32(0x1F600 + n).unwrap().to_string(),
        on: true,
    };
    let full = u32::try_from(MAX_LINE_EMOJI).unwrap();
    for n in 0..full {
        tokio::time::advance(LIMIT_WINDOW).await;
        poke(&handle, &mut clients, 0, press(n)).await;
    }
    let refused = poke(&handle, &mut clients, 1, press(full)).await;
    assert!(matches!(
        refused[1].as_slice(),
        [ServerMessage::ChatRefused {
            reason: ChatRefusal::LineIsFull
        }]
    ));
    silent(&refused[0]);
    let joined = poke(&handle, &mut clients, 1, press(0)).await;
    assert!(matches!(
        joined[0].as_slice(),
        [ServerMessage::ChatReacted { .. }]
    ));
}

fn gif(url: &str) -> ChatGif {
    ChatGif {
        id: "happy-cat".into(),
        url: url.into(),
        width: 300,
        height: 200,
        title: "Happy\ncat".into(),
    }
}

const PICTURE: &str = "https://static.klipy.com/ii/ab/happy.gif";

#[rstest]
#[case::from_a_player(Some("key"), PICTURE, None, true)]
#[case::from_a_spectator(Some("key"), PICTURE, Some("Eve"), true)]
#[case::from_another_host(Some("key"), "https://example.com/happy.gif", None, false)]
#[case::without_a_key(None, PICTURE, None, false)]
#[tokio::test(start_paused = true)]
async fn a_gif_is_a_line_when_it_is_the_services_and_the_server_has_a_key(
    #[case] key: Option<&'static str>,
    #[case] url: &str,
    #[case] watcher: Option<&str>,
    #[case] taken: bool,
) {
    let config = mtg_server::GameConfig {
        gif_key: key,
        ..roomy()
    };
    let setup = table_setup(2, 3);
    let handle = spawn_game_with(game_id(1), setup, MemoryStore::new(), config).unwrap();
    let mut clients = vec![
        Client::join(&handle, 0).await,
        Client::join(&handle, 1).await,
    ];
    for client in &mut clients {
        let told = client
            .drain()
            .into_iter()
            .find_map(|message| match message {
                ServerMessage::ChatRoom { gif_key, .. } => gif_key,
                _ => None,
            });
        assert_eq!(told.as_deref(), key, "a page is told the key as it joins");
    }
    for client in &clients {
        client.say(&handle, ClientMessage::Ready).await;
    }
    if let Some(name) = watcher {
        let page = Page::open(&handle, account(1, name)).await.0;
        let talk = Talk::Gif(gif(url));
        handle
            .watcher_says(page.who.user.unwrap(), talk)
            .await
            .unwrap();
    } else {
        let message = ClientMessage::ChatGif { gif: gif(url) };
        handle.send(seat(0), message).await.unwrap();
    }
    handle.status().await.unwrap();
    for (n, client) in clients.iter_mut().enumerate() {
        let got = client.drain();
        let shown = got.iter().find_map(|message| match message {
            ServerMessage::Chat(line) => Some((line.text.as_str(), line.gif.clone())),
            _ => None,
        });
        let wanted = ChatGif {
            title: "Happy cat".into(),
            ..gif(url)
        };
        assert_eq!(shown, taken.then_some(("", Some(wanted))));
        let refused = got.iter().any(|message| {
            matches!(message, ServerMessage::ChatRefused { reason } if *reason == ChatRefusal::NoSuchGif)
        });
        assert_eq!(refused, !taken && n == 0, "only the sender is told");
    }
}
