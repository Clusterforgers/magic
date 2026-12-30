//! Talk at the table (`docs/chat.md`): the lines players and spectators say to each other, kept in memory for whoever
//! joins, and the limits on them.

mod calls;
mod emoji;
pub(crate) mod gif;

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_protocol::chat::{
    ChatGif, ChatLine, ChatPerson, ChatReaction, ChatRefusal, ChatWho, KEPT_CHAT_LINES,
    MAX_CHAT_CHARS, MAX_LINE_EMOJI,
};
use mtg_protocol::{ClientMessage, ServerMessage};
use tokio::time::Instant;

use crate::actor::{GameActor, Phase};
use crate::films::Shown;
use crate::store::EventStore;
use crate::user_id::UserId;

/// How many lines one person may say within [`LIMIT_WINDOW`].
pub const LINES_AT_ONCE: usize = 5;

/// How many reactions, to lines and to the table together, one person may make within [`LIMIT_WINDOW`].
pub const REACTIONS_AT_ONCE: usize = 10;

/// How many reactions everybody who watches may make together within [`LIMIT_WINDOW`], so a crowd cannot cover the game.
pub const WATCHERS_REACTIONS_AT_ONCE: usize = 30;

/// How many reactions to the table a game keeps for its replay.
pub const KEPT_REACTIONS: usize = 500;

/// The time the limits on one person count over.
pub const LIMIT_WINDOW: Duration = Duration::from_secs(5);

/// What a person says: all a spectator can send to a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Talk {
    /// A line of chat.
    Line {
        /// The text as it was sent.
        text: String,
        /// Whom the writer picked from the list of names, to tell two of one name apart.
        calls: Vec<ChatWho>,
    },
    /// A GIF, a line of its own.
    Gif(ChatGif),
    /// An emoji put on a line or taken away.
    OnLine {
        /// The line's number.
        line: u64,
        /// The emoji.
        emoji: String,
        /// Whether it is put there.
        on: bool,
    },
    /// An emoji shown to the table.
    ToTable {
        /// The emoji.
        emoji: String,
        /// The object on the stack it is about.
        about: Option<ObjectId>,
    },
}

impl Talk {
    /// `message` as something said, or the message back when it is a move or a request of a seat.
    pub fn of(message: ClientMessage) -> Result<Talk, Box<ClientMessage>> {
        match message {
            ClientMessage::Chat { text, calls } => Ok(Talk::Line { text, calls }),
            ClientMessage::ChatGif { gif } => Ok(Talk::Gif(gif)),
            ClientMessage::ChatReact { line, emoji, on } => Ok(Talk::OnLine { line, emoji, on }),
            ClientMessage::TableReact { emoji, about } => Ok(Talk::ToTable { emoji, about }),
            other => Err(Box::new(other)),
        }
    }
}

/// What has been said at one table and by whom; never stored.
#[derive(Debug, Clone)]
pub(crate) struct Room {
    /// What the seats are called; empty for a seat nobody holds.
    names: Vec<String>,
    lines: VecDeque<ChatLine>,
    /// The number of the next line.
    next: u64,
    /// Every account that watched, in the order they came; a watcher's number is its place here.
    accounts: Vec<(UserId, String)>,
    /// When each person said their last lines.
    said: HashMap<ChatWho, VecDeque<Instant>>,
    /// When each person made their last reactions.
    reacted: HashMap<ChatWho, VecDeque<Instant>>,
    /// When anybody who watches made the last reactions.
    watchers_reacted: VecDeque<Instant>,
    /// How many reactions to the table were kept for the replay.
    kept_reactions: usize,
}

impl Room {
    /// A room nobody has spoken in, for seats called `names`.
    pub(crate) fn new(names: Vec<String>) -> Room {
        // Starting at the clock keeps numbers rising across a restart, so no page takes a new line for an old one.
        let start = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(0));
        Room {
            names,
            lines: VecDeque::new(),
            next: start,
            accounts: Vec::new(),
            said: HashMap::new(),
            reacted: HashMap::new(),
            watchers_reacted: VecDeque::new(),
            kept_reactions: 0,
        }
    }

    /// What `seat` is called; empty for a seat nobody holds.
    pub(crate) fn seat_name(&self, seat: PlayerId) -> &str {
        self.names.get(seat.index()).map_or("", String::as_str)
    }

    /// Notes who holds `seat` now; what the one before them said stays under their name and is nobody's here.
    pub(crate) fn seat(&mut self, seat: PlayerId, name: &str) {
        if let Some(slot) = self.names.get_mut(seat.index()) {
            name.clone_into(slot);
        }
        if name.is_empty() {
            let left = ChatWho::Seat(seat);
            for line in &mut self.lines {
                let reactors = line.reactions.iter_mut().flat_map(|r| &mut r.by);
                for person in reactors.chain([&mut line.by]) {
                    if person.who == left {
                        person.who = ChatWho::Gone;
                    }
                }
            }
            self.said.remove(&left);
            self.reacted.remove(&left);
        }
    }

    /// The number of the account `user`, a new one when it comes for the first time; it goes by `name` from now on.
    pub(crate) fn number(&mut self, user: UserId, name: &str) -> u32 {
        let known = self
            .accounts
            .iter()
            .position(|(account, _)| *account == user);
        let place = known.unwrap_or(self.accounts.len());
        match self.accounts.get_mut(place) {
            Some(account) => name.clone_into(&mut account.1),
            None => self.accounts.push((user, name.to_owned())),
        }
        u32::try_from(place).unwrap_or(u32::MAX)
    }

    /// Whether anybody has said something.
    fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Takes `line` in under the next number and forgets the oldest past [`KEPT_CHAT_LINES`].
    fn keep(
        &mut self,
        from: PlayerId,
        by: ChatPerson,
        text: String,
        calls: Vec<ChatPerson>,
        gif: Option<ChatGif>,
    ) -> ChatLine {
        let line = ChatLine {
            line: self.next,
            from,
            by,
            text,
            gif,
            calls,
            reactions: Vec::new(),
        };
        self.next += 1;
        self.lines.push_back(line.clone());
        if self.lines.len() > KEPT_CHAT_LINES {
            self.lines.pop_front();
        }
        line
    }

    /// Counts one more line of `who` at `now`, or says how long they wait for it.
    fn count_line(&mut self, who: ChatWho, now: Instant) -> Result<(), ChatRefusal> {
        let said = self.said.entry(who).or_default();
        take_turn(said, LINES_AT_ONCE, now).map_err(|wait_ms| ChatRefusal::TooManyLines { wait_ms })
    }

    /// Counts one more reaction of `who` at `now`, or says how long they wait for it.
    fn count_reaction(&mut self, who: ChatWho, now: Instant) -> Result<(), ChatRefusal> {
        let own = self.reacted.entry(who).or_default();
        take_turn(own, REACTIONS_AT_ONCE, now)
            .and_then(|()| {
                if matches!(who, ChatWho::Watcher(_)) {
                    take_turn(&mut self.watchers_reacted, WATCHERS_REACTIONS_AT_ONCE, now)
                } else {
                    Ok(())
                }
            })
            .map_err(|wait_ms| ChatRefusal::TooManyReactions { wait_ms })
    }

    /// Puts `emoji` of `by` on line `number` or takes it away, and gives all reactions of the line; `None` when nothing
    /// changes, as for a line that is forgotten.
    fn react(
        &mut self,
        number: u64,
        by: &ChatPerson,
        emoji: &str,
        on: bool,
    ) -> Result<Option<Vec<ChatReaction>>, ChatRefusal> {
        let Some(line) = self.lines.iter_mut().find(|line| line.line == number) else {
            return Ok(None);
        };
        let place = line.reactions.iter().position(|r| r.emoji == emoji);
        let mine = |reaction: &ChatReaction| reaction.by.iter().position(|p| p.who == by.who);
        match (on, place) {
            (true, Some(place)) => {
                let reaction = &mut line.reactions[place];
                if mine(reaction).is_some() {
                    return Ok(None);
                }
                reaction.by.push(by.clone());
            }
            (true, None) => {
                if line.reactions.len() >= MAX_LINE_EMOJI {
                    return Err(ChatRefusal::LineIsFull);
                }
                line.reactions.push(ChatReaction {
                    emoji: emoji.to_owned(),
                    by: vec![by.clone()],
                });
            }
            (false, place) => {
                let Some(place) = place else {
                    return Ok(None);
                };
                let Some(at) = mine(&line.reactions[place]) else {
                    return Ok(None);
                };
                line.reactions[place].by.remove(at);
                if line.reactions[place].by.is_empty() {
                    line.reactions.remove(place);
                }
            }
        }
        Ok(Some(line.reactions.clone()))
    }
}

/// Notes `now` among the `times` of the last [`LIMIT_WINDOW`] unless there are `most` already: then the milliseconds
/// until the next is free.
fn take_turn(times: &mut VecDeque<Instant>, most: usize, now: Instant) -> Result<(), u32> {
    while times
        .front()
        .is_some_and(|at| now.duration_since(*at) >= LIMIT_WINDOW)
    {
        times.pop_front();
    }
    if times.len() >= most {
        let wait = times.front().map_or(Duration::ZERO, |oldest| {
            LIMIT_WINDOW.saturating_sub(now.duration_since(*oldest))
        });
        return Err(u32::try_from(wait.as_millis()).unwrap_or(u32::MAX).max(1));
    }
    times.push_back(now);
    Ok(())
}

/// `text` as one line: control characters and line breaks are spaces, none at either end.
pub(crate) fn one_line(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    flat.trim().to_owned()
}

impl<S: EventStore> GameActor<S> {
    /// `who` with their name at this moment.
    fn chat_person(&self, who: ChatWho) -> ChatPerson {
        let (name, sees_hands) = match who {
            ChatWho::Seat(seat) => (self.room.names.get(seat.index()).cloned(), false),
            ChatWho::Watcher(number) => (
                usize::try_from(number)
                    .ok()
                    .and_then(|place| self.room.accounts.get(place))
                    .map(|(_, name)| name.clone()),
                self.seats.watcher_sees_hands(number),
            ),
            ChatWho::Gone => (None, false),
        };
        ChatPerson {
            who,
            name: name.unwrap_or_default(),
            sees_hands,
        }
    }

    /// Everybody who watches, each account once however many pages it has open.
    fn chat_watchers(&mut self) -> Vec<ChatPerson> {
        let mut numbers: Vec<u32> = Vec::new();
        for number in self
            .seats
            .watchers()
            .iter()
            .filter_map(|watcher| watcher.number)
        {
            if !numbers.contains(&number) {
                numbers.push(number);
            }
        }
        let people = numbers.into_iter().map(ChatWho::Watcher);
        people.map(|who| self.chat_person(who)).collect()
    }

    /// The chat as it stands, for a seat or for the watcher numbered `you`.
    pub(crate) fn chat_room(&self, you: Option<u32>) -> ServerMessage {
        ServerMessage::ChatRoom {
            lines: self.room.lines.iter().cloned().collect(),
            you,
            gif_key: self.gif_key.map(str::to_owned),
        }
    }

    /// Tells a seat that just joined what was said, when there is something to tell.
    pub(crate) fn tell_joiner_chat(&mut self, joiner: PlayerId) {
        if !self.room.is_empty() || self.gif_key.is_some() {
            let room = self.chat_room(None);
            self.seats.send(joiner, room);
        }
    }

    /// What a watcher says, known by the account; one that never came to this table is not heard.
    pub(crate) fn watcher_says(&mut self, account: UserId, talk: Talk) {
        let place = self
            .room
            .accounts
            .iter()
            .position(|(user, _)| *user == account);
        if let Some(number) = place.and_then(|place| u32::try_from(place).ok()) {
            self.say(ChatWho::Watcher(number), talk);
        }
    }

    /// Takes in what `who` says and tells the table, or tells `who` alone why not.
    pub(crate) fn say(&mut self, who: ChatWho, talk: Talk) {
        let said = match talk {
            Talk::Line { text, calls } => self.say_line(who, &text, &calls),
            Talk::Gif(gif) => self.show_gif(who, gif),
            Talk::OnLine { line, emoji, on } => self.react_to_line(who, line, &emoji, on),
            Talk::ToTable { emoji, about } => self.react_to_table(who, emoji, about),
        };
        if let Err(reason) = said {
            self.tell_person(who, ServerMessage::ChatRefused { reason });
        }
    }

    /// Whom `text` calls among the seats and the watchers who are here; nobody calls themselves. A bot is called like
    /// a person and does nothing with it, so a call tells nobody who is one.
    fn chat_calls(&mut self, by: ChatWho, text: &str, picked: &[ChatWho]) -> Vec<ChatPerson> {
        if !text.contains('@') {
            return Vec::new();
        }
        let seats = (0..self.room.names.len()).map(PlayerId::from_index);
        let mut here: Vec<ChatPerson> = seats
            .map(|seat| self.chat_person(ChatWho::Seat(seat)))
            .collect();
        here.extend(self.chat_watchers());
        here.retain(|person| person.who != by);
        calls::called(text, &here, picked)
    }

    fn say_line(
        &mut self,
        who: ChatWho,
        text: &str,
        picked: &[ChatWho],
    ) -> Result<(), ChatRefusal> {
        let text = one_line(text);
        if text.is_empty() {
            return Ok(());
        }
        if text.chars().count() > MAX_CHAT_CHARS {
            return Err(ChatRefusal::TooLong);
        }
        let calls = self.chat_calls(who, &text, picked);
        self.tell_line(who, text, calls, None)
    }

    /// Shows a GIF as a line of its own, under the limit of the lines.
    fn show_gif(&mut self, who: ChatWho, gif: ChatGif) -> Result<(), ChatRefusal> {
        if self.gif_key.is_none() || !gif::is_the_services(&gif) {
            return Err(ChatRefusal::NoSuchGif);
        }
        let gif = ChatGif {
            title: one_line(&gif.title),
            ..gif
        };
        self.tell_line(who, String::new(), Vec::new(), Some(gif))
    }

    fn tell_line(
        &mut self,
        who: ChatWho,
        text: String,
        calls: Vec<ChatPerson>,
        gif: Option<ChatGif>,
    ) -> Result<(), ChatRefusal> {
        let by = self.chat_person(who);
        let from = match who {
            ChatWho::Seat(seat) => seat,
            ChatWho::Watcher(_) | ChatWho::Gone => self.seats.spectator(),
        };
        let room = std::sync::Arc::make_mut(&mut self.room);
        room.count_line(who, Instant::now())?;
        let line = room.keep(from, by, text, calls, gif);
        self.seats.broadcast(&ServerMessage::Chat(line));
        Ok(())
    }

    fn react_to_line(
        &mut self,
        who: ChatWho,
        line: u64,
        emoji: &str,
        on: bool,
    ) -> Result<(), ChatRefusal> {
        if !emoji::is_one_emoji(emoji) {
            return Ok(());
        }
        let by = self.chat_person(who);
        let room = std::sync::Arc::make_mut(&mut self.room);
        room.count_reaction(who, Instant::now())?;
        if let Some(reactions) = room.react(line, &by, emoji, on)? {
            self.seats
                .broadcast(&ServerMessage::ChatReacted { line, reactions });
        }
        Ok(())
    }

    fn react_to_table(
        &mut self,
        who: ChatWho,
        emoji: String,
        about: Option<ObjectId>,
    ) -> Result<(), ChatRefusal> {
        if !emoji::is_one_emoji(&emoji) {
            return Ok(());
        }
        let by = self.chat_person(who);
        std::sync::Arc::make_mut(&mut self.room).count_reaction(who, Instant::now())?;
        // The stack is public; any other object is not named, so a number tells nobody anything.
        let about = about.filter(|object| match &self.phase {
            Phase::Running(running) => running.engine.state().stack().contains(object),
            Phase::Lobby { .. } => false,
        });
        self.keep_reaction(&emoji, &by, about);
        self.seats
            .broadcast(&ServerMessage::TableReacted { emoji, by, about });
        Ok(())
    }

    /// Keeps a reaction for the replay, at the place in the game it was made; what is said in the lobby, after the end or
    /// past [`KEPT_REACTIONS`] is gone.
    fn keep_reaction(&mut self, emoji: &str, by: &ChatPerson, about: Option<ObjectId>) {
        let (Some(recorder), Phase::Running(running)) = (&self.recorder, &self.phase) else {
            return;
        };
        if running.engine.result().is_some() || self.room.kept_reactions >= KEPT_REACTIONS {
            return;
        }
        std::sync::Arc::make_mut(&mut self.room).kept_reactions += 1;
        recorder.reacted(Shown {
            events: running.engine.events().len(),
            emoji: emoji.to_owned(),
            by: ChatPerson {
                sees_hands: false,
                ..by.clone()
            },
            about,
        });
    }

    /// Sends `message` to one person: a seat, or every page a watcher has open.
    fn tell_person(&mut self, who: ChatWho, message: ServerMessage) {
        match who {
            ChatWho::Seat(seat) => self.seats.send(seat, message),
            ChatWho::Watcher(number) => self.seats.send_watcher(number, &message),
            ChatWho::Gone => {}
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the limit takes a burst, refuses the next with the time that is left and frees places one by one; a room keeps the newest lines under rising numbers; an account keeps its number; a line is one line of text; and what somebody said before they left a lobby seat is not the next holder's.
    use super::*;
    use rstest::rstest;
    use uuid::Uuid;

    fn person(seat: usize) -> ChatPerson {
        ChatPerson {
            who: ChatWho::Seat(PlayerId::from_index(seat)),
            name: format!("Seat {seat}"),
            sees_hands: false,
        }
    }

    #[rstest]
    #[case(5, &[(0, 7, 5), (4_900, 2, 0), (5_000, 7, 5)])]
    #[case(2, &[(0, 1, 1), (3_000, 3, 1), (5_000, 3, 1), (8_000, 1, 1)])]
    #[case(10, &[(0, 25, 10), (60_000, 25, 10)])]
    fn a_burst_is_taken_and_the_next_waits(
        #[case] most: usize,
        #[case] schedule: &[(u64, usize, usize)],
    ) {
        let begin = Instant::now();
        let mut times = VecDeque::new();
        for &(at_ms, tries, taken) in schedule {
            let now = begin + Duration::from_millis(at_ms);
            let mut got = 0;
            for _ in 0..tries {
                match take_turn(&mut times, most, now) {
                    Ok(()) => got += 1,
                    Err(wait_ms) => {
                        let mut later = times.clone();
                        let then = now + Duration::from_millis(wait_ms.into());
                        assert!(wait_ms <= 5_000);
                        assert_eq!(
                            take_turn(&mut later, most, then),
                            Ok(()),
                            "the wait is true"
                        );
                    }
                }
            }
            assert_eq!(got, taken, "at {at_ms} ms");
        }
    }

    #[rstest]
    #[case(3)]
    #[case(KEPT_CHAT_LINES)]
    #[case(KEPT_CHAT_LINES * 2 + 7)]
    fn the_newest_lines_are_kept_under_rising_numbers(#[case] said: usize) {
        let mut room = Room::new(vec!["A".into(), "B".into()]);
        for n in 0..said {
            room.keep(PlayerId(0), person(0), n.to_string(), Vec::new(), None);
        }
        assert_eq!(room.lines.len(), said.min(KEPT_CHAT_LINES));
        assert_eq!(
            room.lines.back().map(|line| line.text.clone()),
            Some((said - 1).to_string())
        );
        let numbers: Vec<u64> = room.lines.iter().map(|line| line.line).collect();
        assert!(numbers.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn an_account_keeps_its_number_and_two_of_one_name_have_two() {
        let mut room = Room::new(Vec::new());
        let user = |n: u128| UserId(Uuid::from_u128(n));
        let first = room.number(user(1), "Eve");
        let second = room.number(user(2), "Eve");
        assert_ne!(first, second);
        assert_eq!(room.number(user(1), "Eva"), first);
        assert_eq!(room.accounts[0].1, "Eva", "one name: the newest");
    }

    #[rstest]
    #[case("  hi  ", "hi")]
    #[case("a\nb\tc", "a b c")]
    #[case("\u{0}\n ", "")]
    #[case("👨‍👩‍👧 ok", "👨‍👩‍👧 ok")]
    fn text_becomes_one_line(#[case] text: &str, #[case] line: &str) {
        assert_eq!(one_line(text), line);
    }

    #[test]
    fn a_seat_given_up_leaves_its_lines_under_the_old_name() {
        let mut room = Room::new(vec!["A".into(), "B".into()]);
        room.keep(PlayerId(0), person(0), "mine".into(), Vec::new(), None);
        room.keep(PlayerId(1), person(1), "theirs".into(), Vec::new(), None);
        room.seat(PlayerId(1), "");
        room.seat(PlayerId(1), "Cy");
        let who: Vec<(ChatWho, &str)> = room
            .lines
            .iter()
            .map(|line| (line.by.who, line.by.name.as_str()))
            .collect();
        assert_eq!(
            who,
            [
                (ChatWho::Seat(PlayerId(0)), "Seat 0"),
                (ChatWho::Gone, "Seat 1")
            ]
        );
        assert_eq!(room.names[1], "Cy");
    }
}
