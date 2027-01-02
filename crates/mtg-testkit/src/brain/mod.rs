//! Bot brains: what answers a seat's decisions for a server bot or a test harness, from random play to a heuristic
//! player that searches clones of the engine.
//!
//! Every brain implements [`SeatBrain`]. [`Level::Easy`] is [`EasyBrain`] (a land when it can, else a random legal
//! answer); [`Level::Normal`], [`Level::Hard`] and [`Level::VeryHard`] are a [`HeuristicBot`] with
//! [`Settings::NORMAL`], [`Settings::HARD`] or [`Settings::VERY_HARD`]. A brain reads the table only through [`Seen`]
//! (the shared zones, its own hand, every count), never another seat's hand or a library; Hard and Very Hard search
//! copies whose hidden cards are redealt ([`Engine::redeal`]), so no simulation draws a real hidden card. A brain plays
//! for its team: teammates are its own side in every evaluation. [`Deep`] is a determinized Monte Carlo search over a
//! seat's candidate answers that a level's settings may add.

mod again;
pub mod aim;
mod aside;
mod bound;
mod charge;
pub mod choices;
pub mod clash;
pub mod clock;
pub mod combat;
pub mod combo;
pub mod deep;
pub mod endgame;
pub mod eval;
pub mod fights;
pub mod haunt;
mod kept;
pub mod knobs;
mod later;
pub mod leavings;
pub mod naming;
pub mod needs;
mod openings;
mod peril;
pub mod priority;
mod purse;
pub mod questions;
mod race;
pub mod reading;
mod reckon;
pub mod rules;
pub mod satchel;
mod searches;
pub mod seen;
pub mod sim;
pub mod spotlight;
pub mod suite;
pub mod table;
pub mod targets;
pub mod threat;
pub mod together;
pub mod tried;
mod truce;
mod untold;
pub mod volley;
pub mod walkers;
pub mod wanted;
pub mod windows;
pub mod winner;

use std::collections::HashMap;
use std::time::Instant;

use mtg_core::halt::{self, Halt};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::Target;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::loops::LoopAnswer;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};

pub use deep::Deep;
pub use seen::Seen;
pub use sim::{Horizon, PACED_WORK, Search, Settings};

use combo::decks;
use combo::rounds::{self, Script};
use knobs::{Rule, follows};

use crate::bot::RandomBot;
use crate::loop_answer::{self, Again};

/// How well a bot plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Level {
    /// Random legal answers, a land whenever it can play one.
    Easy,
    /// Heuristics with a shallow search ([`Settings::NORMAL`]).
    #[default]
    Normal,
    /// Heuristics with a deeper search that looks through the next turn's combat, and a light tree search
    /// ([`Settings::HARD`]).
    Hard,
    /// Hard's search with a bigger budget in several redealt worlds, the answer most of them give winning
    /// ([`Settings::VERY_HARD`]).
    VeryHard,
}

/// What answers one seat's decisions.
pub trait SeatBrain: Send {
    /// The answer to `decision`; `table` is the game it is pending in, when the caller has it. A brain must read the
    /// table only as the seat may ([`Seen`]).
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer;

    /// Sets the share of its clock and budget the brain may spend on its next answers, from 0 to 1 (a busy server
    /// lowers it); a brain that does not search ignores it.
    fn set_budget(&mut self, _share: f64) {}

    /// Sets when the next decision was asked, so the decision cap ([`clock::DECISION_CAP`]) also counts the wait before
    /// the brain thinks (a server queueing for a thinking slot); a brain that does not search ignores it.
    fn set_asked(&mut self, _at: Instant) {}

    /// Tells the brain the players whose deck lists the table shows although its rules hide the lists (unchanged precons);
    /// a brain that does not read them ignores it.
    fn set_lists(&mut self, _open: &[PlayerId]) {}

    /// Whether the brain waits to answer its own spell or ability, which no table asks a seat about by itself: it holds
    /// priority until this ends.
    fn holds_priority(&self) -> bool {
        false
    }
}

/// The brain of `seat` at `level` in a game seeded with `seed`; `timed` caps each decision by the level's clock (the
/// answers then depend on the machine's speed too).
pub fn brain(level: Level, seed: u64, seat: PlayerId, timed: bool) -> Box<dyn SeatBrain> {
    let settings = |settings: Settings| if timed { settings } else { settings.untimed() };
    brain_with(level, seed, seat, settings)
}

/// The untimed brain of `seat` at `level` whose tree search plays what its clock reaches at a live table
/// ([`Settings::paced`]): a simulator's bot, as strong as a live one and replaying with the seed.
pub fn paced_brain(level: Level, seed: u64, seat: PlayerId) -> Box<dyn SeatBrain> {
    brain_with(level, seed, seat, Settings::paced)
}

/// The brain of `seat` at `level`, its settings passed through `settings`.
fn brain_with(
    level: Level,
    seed: u64,
    seat: PlayerId,
    settings: impl Fn(Settings) -> Settings,
) -> Box<dyn SeatBrain> {
    match level {
        Level::Easy => Box::new(EasyBrain::new(seed, seat)),
        Level::Normal => Box::new(HeuristicBot::new(seed, seat, settings(Settings::NORMAL))),
        Level::Hard => Box::new(HeuristicBot::new(seed, seat, settings(Settings::HARD))),
        Level::VeryHard => Box::new(HeuristicBot::new(seed, seat, settings(Settings::VERY_HARD))),
    }
}

/// The stream of a seat's random choices in a game seeded with `seed`.
fn stream(seat: PlayerId) -> u64 {
    0xB07 + seat.index() as u64
}

/// Easy: a land whenever it can play one, otherwise a random legal answer that aims nothing at the wrong side.
#[derive(Debug, Clone)]
pub struct EasyBrain {
    random: RandomBot,
    /// Where the seat's triggers were aimed this turn.
    again: Again,
}

impl EasyBrain {
    /// The brain of `seat` in a game seeded with `seed`: its random choices replay with the seed.
    pub fn new(seed: u64, seat: PlayerId) -> EasyBrain {
        EasyBrain {
            random: RandomBot::new(seed, stream(seat)),
            again: Again::default(),
        }
    }
}

impl SeatBrain for EasyBrain {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        if let DecisionKind::Priority(options) = &decision.kind
            && let Some(land) = options.playable_lands.first()
        {
            return Answer::Priority(PriorityAction::PlayLand(*land));
        }
        if let Some(engine) = table {
            if let DecisionKind::Loop(options) = &decision.kind {
                return loop_answer::loop_answer_in(engine.state(), decision.player, options);
            }
            if let Some(answer) = self.again.ended(engine, decision) {
                return answer;
            }
        }
        let answer = match table.and_then(|engine| aim::narrowed(engine, decision)) {
            Some(aim::Narrowed::Answer(answer)) => answer,
            Some(aim::Narrowed::Decision(decision)) => self.random.choose(&decision),
            None => self.random.choose(decision),
        };
        if let Some(engine) = table {
            self.again.note(engine, decision, &answer);
        }
        answer
    }
}

/// Plays a seat with heuristics and a budgeted search on engine clones ([`Search`]).
// Independent marks of the turn and of the combo under way.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone)]
pub struct HeuristicBot {
    seat: PlayerId,
    settings: Settings,
    /// Those it was made with: [`HeuristicBot::settings`] are quicker ones for a while.
    level: Settings,
    seed: u64,
    asked: u64,
    random: RandomBot,
    /// The turn the plays below were made in.
    turn: u32,
    /// The plays made this turn.
    played: Vec<PriorityAction>,
    /// The step of the last decision, and how many plays of the turn came before it.
    step: Option<Step>,
    earlier: usize,
    /// The share of the deep search's budget it may spend ([`SeatBrain::set_budget`]).
    budget: f64,
    /// What the tree search learnt about the seat's answers this game ([`deep::History`]).
    history: deep::History,
    /// When the decision being answered was asked.
    started: Instant,
    /// When its search ends at the latest.
    cap: Instant,
    /// The answer the decision under way gets when its time ends before a better one is found.
    standing: Option<Answer>,
    /// When the next decision was asked, if the caller said ([`SeatBrain::set_asked`]).
    next_asked: Option<Instant>,
    /// The bot backed out of paying for its attack: the declaration that comes back does only what the rules require.
    backed_out: bool,
    /// The answer that stands for a crowd of equal triggers.
    together: together::Together,
    /// The offers the seat took this turn.
    again: Again,
    /// What the seat had when it last looked for a way through its own combo and found none.
    no_way: Option<combo::plan::Means>,
    /// The plays of its own combo that are still to come.
    script: Script,
    /// The pieces the combo under way is aimed at, until the seat has priority with nothing of it left.
    going: Vec<u16>,
    /// Whether the plays of its own combo are under way, the last one still to resolve among them.
    on_its_way: bool,
    /// The pieces of the combo it wins this turn's combats with; empty while it does not.
    assault: Vec<u16>,
    /// Whether it has been asked for an attack this turn.
    sent: bool,
    /// The players whose deck lists the table shows beside the house rule ([`SeatBrain::set_lists`]).
    lists: Vec<PlayerId>,
    /// The libraries as they lay when the seat last asked what of the lists it knows is unseen.
    shelves: decks::Shelves,
    /// How often the seat began one this turn.
    begun: usize,
    /// Whether the last one it began draws cards: what wins may have come with them.
    draws: bool,
    /// The spell that breaks an opponent's combo while it is cast, and what it is aimed at.
    breaking: Option<(ObjectId, ObjectId)>,
    /// How often this turn it looked for a way in vain.
    in_vain: usize,
    /// How often in the game it looked in vain for a way with these pieces: some win in combat alone.
    hopeless: HashMap<Vec<u16>, usize>,
}

/// The longest a timed bot looks for a forced win ([`endgame::forced_win`]).
const ENDGAME_TIME: std::time::Duration = std::time::Duration::from_millis(400);

/// How often one play (an ability, say) may be made in a turn.
const REPEATS: usize = 3;

/// How often an ability that costs mana may be used in a turn.
const SINKS: usize = 10;

/// The redealt worlds in which an ability that changes nothing is read.
const WORLDS: u64 = 3;

/// How many plays a heuristic bot makes in one turn before it only passes.
const TURN_PLAYS: usize = 40;
/// The simulations a look for a way through the seat's own combo takes at most.
const COMBO_SIMS: u32 = 900;
/// How often a seat begins its own combo in a turn: a loop the engine shortens ends as the first opponent dies.
const COMBO_TRIES: usize = 8;
/// How often in a turn a seat looks in vain for a way to win with a combo it holds.
const VAIN: usize = 3;
/// How often in a game it looks in vain with the same pieces.
const HOPELESS: usize = 5;

impl HeuristicBot {
    /// The bot of `seat` in a game seeded with `seed`, searching with `settings`.
    pub fn new(seed: u64, seat: PlayerId, settings: Settings) -> HeuristicBot {
        HeuristicBot {
            seat,
            settings,
            level: settings,
            seed,
            asked: 0,
            random: RandomBot::new(seed, stream(seat)),
            turn: 0,
            played: Vec::new(),
            step: None,
            earlier: 0,
            budget: 1.0,
            history: deep::History::default(),
            started: Instant::now(),
            cap: clock::cap(Instant::now()),
            next_asked: None,
            standing: None,
            backed_out: false,
            together: together::Together::default(),
            again: Again::default(),
            no_way: None,
            script: Script::default(),
            going: Vec::new(),
            on_its_way: false,
            assault: Vec::new(),
            sent: false,
            shelves: decks::Shelves::default(),
            lists: Vec::new(),
            begun: 0,
            draws: false,
            breaking: None,
            in_vain: 0,
            hopeless: HashMap::new(),
        }
    }

    /// `answer` as the table can take it under an attack tax (CR 508.1h): a declaration of attackers is cut back to the
    /// mana the seat surely has, and after backing out of paying for one the next declaration does only what the rules
    /// require, so the seat never declares the same attack again and again.
    fn payable(&mut self, decision: &Decision, answer: Answer, table: Option<&Engine>) -> Answer {
        match (&decision.kind, answer) {
            (DecisionKind::DeclareAttackers(options), Answer::DeclareAttackers(attack)) => {
                if std::mem::take(&mut self.backed_out) {
                    Answer::DeclareAttackers(options.legal_attack())
                } else {
                    let attack = crate::bot::affordable_attack(options, &attack);
                    let answer = Answer::DeclareAttackers;
                    answer(taken_attack(table, decision, options, attack, answer))
                }
            }
            (
                DecisionKind::DeclareAttackers(options),
                Answer::DeclareExerting {
                    attackers, exert, ..
                },
            ) => {
                let exerting = |attack: combat::Attack| {
                    let sent = |object: &&mtg_core::ids::ObjectId| {
                        attack.iter().any(|(id, _)| id == *object)
                    };
                    let exert = exert.iter().filter(sent).copied().collect();
                    crate::bot::w11a_declaration(attack, exert)
                };
                let attack = if std::mem::take(&mut self.backed_out) {
                    options.legal_attack()
                } else {
                    let attack = crate::bot::affordable_attack(options, &attackers);
                    taken_attack(table, decision, options, attack, exerting)
                };
                exerting(attack)
            }
            (DecisionKind::PayMana(options), answer @ Answer::PayMana(PayChoice::Cancel))
                if options.attack =>
            {
                self.backed_out = true;
                answer
            }
            (_, answer) => answer,
        }
    }

    /// The plays this turn the bot will not make again.
    fn held(&self, engine: &Engine) -> Vec<PriorityAction> {
        let mut held = Vec::new();
        // An Equipment that was moved lies where it was wanted; one that fell off may be put on again.
        for play in self.played.iter().skip(self.earlier) {
            if let PriorityAction::Activate(ability) = play
                && priority::equipment(engine.state(), ability.object) == Some(true)
                && follows(Rule::Undone)
            {
                held.push(play.clone());
            }
        }
        let seen = Seen::new(engine.state(), self.seat);
        for play in &self.played {
            let most = if untold::looks(&seen, play) {
                1
            } else if priority::spends_mana(engine.state(), play) {
                SINKS
            } else {
                REPEATS
            };
            if self.played.iter().filter(|p| *p == play).count() >= most && !held.contains(play) {
                held.push(play.clone());
            }
        }
        held.extend(self.again.used_up(engine, self.seat));
        if let Some(DecisionKind::Priority(options)) = engine.decision().map(|asked| &asked.kind) {
            let plays = priority::plays(&seen, options).into_iter();
            held.extend(plays.filter(|play| later::stations_early(&seen, play)));
        }
        held
    }

    /// The answer to `decision`, pending in `engine`: what [`HeuristicBot::weighed`] finds, or in place of ending the turn
    /// what the mana left over still buys ([`aside::left_over`]).
    fn answer(&mut self, decision: &Decision, engine: &Engine) -> Answer {
        let seen = Seen::new(engine.state(), self.seat);
        let ahead = self.settings.deep.is_some();
        let known: Vec<PlayerId> = seen
            .state()
            .players()
            .iter()
            .map(mtg_engine::player::Player::id)
            .filter(|player| self.knows_list(engine, *player))
            .collect();
        let idle = matches!(decision.kind, DecisionKind::Priority(_)) && seen.stack().is_empty();
        if idle && self.script.is_over() {
            self.going.clear();
            self.on_its_way = false;
        }
        let pieces = self.going.clone();
        let mut shelves = std::mem::take(&mut self.shelves);
        // A round that is over may begin the next by itself (Dualcaster Mage copies what brings it back).
        let enough = self.script.is_over()
            && !self.script.may_win()
            && !pieces.is_empty()
            && follows(Rule::Circles);
        let going = |work: &mut dyn FnMut() -> Answer| {
            combo::going::with(&pieces, || combo::going::ended(enough, work))
        };
        let answer = going(&mut || {
            let mut work = || eval::facing(&seen, ahead, || self.weighed(decision, engine));
            let knobs = knobs::knobs();
            // Only a tree search has playouts to judge.
            let judges = knobs.winner > if ahead { 0.5 } else { 1.5 };
            // Only where there are several to aim at and something to decide.
            let aims = knobs.winner_aim > if ahead { 1.5 } else { 0.5 };
            let aims = aims && threat::many_opponents(&seen) && looks_ahead(engine, decision);
            if knobs.combos > 0.5 || judges || aims {
                let known = |player| known.contains(&player);
                decks::knowing_from(&mut shelves, &seen, known, work)
            } else {
                work()
            }
        });
        self.shelves = shelves;
        if answer == Answer::Priority(PriorityAction::Pass)
            && let DecisionKind::Priority(options) = &decision.kind
            && self.played.len() < TURN_PLAYS
            && let Some(play) = aside::left_over(&seen, options)
            && !self.held(engine).contains(&play)
        {
            self.played.push(play.clone());
            return Answer::Priority(play);
        }
        answer
    }

    /// The next play of the seat's own combo when it wins from here; looked for once with the same means.
    fn finish(
        &mut self,
        engine: &Engine,
        options: &mtg_engine::decision::PriorityOptions,
        key: u64,
    ) -> Option<PriorityAction> {
        let seen = Seen::new(engine.state(), self.seat);
        if !self.script.is_over() && !seen.stack().is_empty() {
            // What was begun resolves first, unless an opponent answers it.
            let own = |id: &mtg_core::ids::ObjectId| seen.controller(*id) == Some(self.seat);
            if !seen.stack().iter().all(own) {
                return None;
            }
            if !self.script.replies() || self.script.lets_one_go() {
                return Some(PriorityAction::Pass);
            }
        }
        if let Some(next) = self.script.pull() {
            self.on_its_way = true;
            if let Some(play) = rounds::plays_now(engine, self.seat, &next) {
                return Some(play);
            }
            self.script = Script::default();
        }
        let settings = Settings {
            sims: COMBO_SIMS,
            ..self.settings.quick()
        };
        let mut search = Search::new(self.seat, settings, key).capped(self.cap);
        let pool = seen.state().player(self.seat);
        if follows(Rule::Assemble)
            && pool.is_some_and(|player| player.mana().total() >= rounds::FLOATS)
            && let Some(mut script) = rounds::spend(&mut search, engine, key)
            && let Some(next) = script.pull()
        {
            self.script = script;
            self.on_its_way = true;
            return Some(next.play);
        }
        if self.draws
            && let Some(mut script) = rounds::wins_at_once(&mut search, engine, key)
            && let Some(next) = script.pull()
        {
            self.script = script;
            self.on_its_way = true;
            return Some(next.play);
        }
        // A win that did not come is not tried for again all turn.
        if self.begun >= COMBO_TRIES {
            return None;
        }
        let ways = combo::plan::ways(&seen, options)?;
        let tried = self.hopeless.get(&ways.pieces).copied().unwrap_or(0);
        if self.no_way == Some(ways.means) || self.in_vain >= VAIN || tried >= HOPELESS {
            return None;
        }
        let Some(mut script) = combo::plan::finish(&mut search, engine, &ways, key) else {
            if combo::assault::wins(&mut search, engine, &ways.pieces, key) {
                self.begun += COMBO_TRIES;
                self.assault = ways.pieces;
                return self.assail(engine);
            }
            self.no_way = Some(ways.means);
            self.in_vain += 1;
            self.hopeless.insert(ways.pieces, tried + 1);
            return None;
        };
        // One that brings more without winning is begun twice a turn at most: it has what it takes by then.
        self.draws = script.draws && follows(Rule::Circles);
        self.begun += match script.may_win() {
            true => 1,
            // The library ends, and with it the drawing.
            false if self.draws => 0,
            false => COMBO_TRIES / 2,
        };
        let next = script.pull();
        self.going.clone_from(&script.pieces);
        self.script = script;
        self.on_its_way = true;
        next.map(|next| next.play)
    }

    /// The seat's play where its combo is another combat after every one ([`combo::assault`]); none while none is under way
    /// or an opponent's object is to be answered.
    fn assail(&self, engine: &Engine) -> Option<PriorityAction> {
        let decision = engine.decision()?;
        match combo::assault::play(engine, decision, self.seat, &self.assault)? {
            Answer::Priority(play) => Some(play),
            _ => None,
        }
    }

    /// Counts a question asked at `engine`, forgets what belonged to an earlier turn, and gives the key of its worlds.
    fn asked_at(&mut self, engine: &Engine) -> u64 {
        let turn = engine.state().turn().number();
        if turn != self.turn {
            self.turn = turn;
            self.played.clear();
            self.script = Script::default();
            self.on_its_way = false;
            self.assault.clear();
            self.sent = false;
            self.begun = 0;
            self.draws = false;
            self.in_vain = 0;
        }
        let step = engine.state().turn().step();
        if self.step != Some(step) || self.earlier > self.played.len() {
            self.step = Some(step);
            self.earlier = self.played.len();
        }
        self.asked += 1;
        self.seed ^ self.asked.wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }

    /// Whether the seat knows the deck list of `player`: Hard and Very Hard know every one, the others those the table
    /// shows, by the house rule or as an unchanged precon ([`SeatBrain::set_lists`]).
    pub fn knows_list(&self, engine: &Engine, player: PlayerId) -> bool {
        self.settings.deep.is_some()
            || engine.state().ruleset().open_decks()
            || self.lists.contains(&player)
    }

    /// Whether the plays of the seat's own combo are under way.
    pub fn is_going_off(&self) -> bool {
        !self.script.is_over()
    }

    /// The first play of the seat's own combo at `decision`, when it wins from here ([`combo::plan`]).
    pub fn goes_off(&mut self, decision: &Decision, engine: &Engine) -> Option<Answer> {
        let DecisionKind::Priority(options) = &decision.kind else {
            return None;
        };
        self.begin(Instant::now(), Some(engine));
        let key = self.asked_at(engine);
        let seen = Seen::new(engine.state(), self.seat);
        let play = decks::knowing(&seen, |_| true, || self.finish(engine, options, key))?;
        if play != PriorityAction::Pass {
            self.played.push(play.clone());
        }
        Some(Answer::Priority(play))
    }

    /// What the seat answers to `decision` while its own combo is under way: the attacks of one that adds combats, which
    /// may begin here, and what the plays of any other ask.
    fn under_way(&mut self, decision: &Decision, engine: &Engine, key: u64) -> Option<Answer> {
        let attacks = matches!(decision.kind, DecisionKind::DeclareAttackers(_));
        // A seat with nothing to cast or use is not asked before its first attack.
        if attacks && self.assault.is_empty() && !std::mem::replace(&mut self.sent, true) {
            let settings = Settings {
                sims: COMBO_SIMS,
                ..self.settings.quick()
            };
            let seen = Seen::new(engine.state(), self.seat);
            let mut search = Search::new(self.seat, settings, key).capped(self.cap);
            let pieces = if follows(Rule::Assault) {
                combo::assault::laid(&seen)
            } else {
                Vec::new()
            };
            if !pieces.is_empty() && combo::assault::wins(&mut search, engine, &pieces, key) {
                self.assault = pieces;
            }
        }
        if !self.assault.is_empty() {
            let settings = self.settings.quick();
            let answer = combo::going::with(&self.assault, || {
                combo::assault::play(engine, decision, self.seat, &self.assault).or_else(|| {
                    let asks = !matches!(
                        decision.kind,
                        DecisionKind::Priority(_) | DecisionKind::DeclareAttackers(_)
                    );
                    let mut search = Search::new(self.seat, settings, key);
                    asks.then(|| search.quick(engine, decision))
                })
            });
            if let Some(answer) = answer {
                return Some(answer);
            }
        }
        // A cost or an effect the plays of its combo offer is taken as in the simulation that found them.
        if self.on_its_way
            && follows(Rule::Echo)
            && matches!(
                decision.kind,
                DecisionKind::YesNo(_) | DecisionKind::ChooseCosts(_)
            )
            || self.on_its_way && self.takes_pieces(decision, engine)
        {
            let settings = self.settings.quick();
            return Some(Search::new(self.seat, settings, key).quick(engine, decision));
        }
        None
    }

    /// Whether `decision` asks for cards or several targets, and the combo under way takes its own pieces.
    fn takes_pieces(&self, decision: &Decision, engine: &Engine) -> bool {
        let seen = Seen::new(engine.state(), self.seat);
        match &decision.kind {
            DecisionKind::ChooseCards(options) => combo::going::taken(&seen, options).is_some(),
            DecisionKind::ChooseOption(options) => combo::going::color(&seen, options).is_some(),
            DecisionKind::ChooseTargets(options) => {
                options.max > 1 && combo::going::aimed_together(&seen, options).is_some()
            }
            _ => false,
        }
    }

    /// What the seat answers to `decision` to break a combo that lies whole: the spell that does, then its target.
    fn breaks(&mut self, decision: &Decision, engine: &Engine) -> Option<Answer> {
        match &decision.kind {
            DecisionKind::Priority(options) => {
                let seen = Seen::new(engine.state(), self.seat);
                self.breaking = combo::stops::last_chance(&seen, options);
                let (spell, _) = self.breaking?;
                let play = PriorityAction::CastSpell(spell);
                // One that was taken back is not tried again.
                if self.played.contains(&play) {
                    self.breaking = None;
                    return None;
                }
                self.played.push(play.clone());
                Some(Answer::Priority(play))
            }
            DecisionKind::ChooseTargets(options) => {
                let (_, at) = self.breaking.filter(|(id, _)| *id == options.source)?;
                let legal = options.c10_dice_choosable().iter().copied();
                let aimed = |target: &Target| target.object().is_some_and(|object| object.id == at);
                let target = legal.into_iter().find(aimed)?;
                self.breaking = None;
                Some(targets::target_answer(options, vec![target]))
            }
            _ => None,
        }
    }

    /// The answer the heuristics and the searches find for `decision`.
    fn weighed(&mut self, decision: &Decision, engine: &Engine) -> Answer {
        let key = self.asked_at(engine);
        let pending = engine.decision() == Some(decision);
        if pending
            && let DecisionKind::Priority(options) = &decision.kind
            && let Some(play) = haunt::plan(engine, self.seat, options)
        {
            if play != PriorityAction::Pass {
                self.played.push(play.clone());
            }
            return Answer::Priority(play);
        }
        if pending && let Some(answer) = self.breaks(decision, engine) {
            return answer;
        }
        if pending
            && let DecisionKind::Priority(options) = &decision.kind
            && let Some(play) = satchel::plan(
                &seen::Seen::new(engine.state(), self.seat),
                options,
                &self.held(engine),
            )
        {
            self.played.push(play.clone());
            return Answer::Priority(play);
        }
        if pending
            && !self.script.is_over()
            && let DecisionKind::Loop(options) = &decision.kind
            && options.max > 0
        {
            // The engine's shortcut runs the rounds the seat has still to go.
            let needed = wanted::rounds(engine.state(), self.seat, options);
            let rounds = self.script.told(needed).clamp(1, options.max);
            return Answer::Loop(LoopAnswer::Repeat(rounds));
        }
        if pending && let Some(answer) = self.under_way(decision, engine, key) {
            return answer;
        }
        if pending && let Some(no) = self.again.ended(engine, decision) {
            return no;
        }
        if pending
            && let DecisionKind::Priority(options) = &decision.kind
            && let Some(play) = self.finish(engine, options, key)
        {
            if play != PriorityAction::Pass {
                self.played.push(play.clone());
            }
            return Answer::Priority(play);
        }
        let matters = matches!(
            decision.kind,
            DecisionKind::Priority(_)
                | DecisionKind::DeclareAttackers(_)
                | DecisionKind::DeclareBlockers(_)
                | DecisionKind::ChooseTargets(_)
        );
        // A live table shows no pause at the end step before the seat's turn: the quick look alone answers there.
        if pending && windows::before_its_turn(engine.state(), decision) {
            let kept = self.settings;
            self.settings = kept.quick();
            let answer = self.heuristic(decision, engine, key, pending);
            self.settings = kept;
            return answer;
        }
        if pending && matters && self.settings.votes > 1 {
            return self.voted(decision, engine);
        }
        if pending
            && matters
            && self.settings.endgame
            && (self.played.len() < TURN_PLAYS
                || !matches!(decision.kind, DecisionKind::Priority(_)))
            && let Some(win) = endgame::forced_win(
                engine,
                self.seat,
                decision,
                key,
                self.settings.time.map(|_| self.started + ENDGAME_TIME),
                &self.held(engine),
            )
        {
            if let Answer::Priority(play) = &win
                && *play != PriorityAction::Pass
            {
                self.played.push(play.clone());
            }
            return win;
        }
        if pending
            && matters
            && let Some(deep) = self.settings.deep
        {
            return self.deep_answer(decision, engine, deep, key);
        }
        self.heuristic(decision, engine, key, pending)
    }

    /// The heuristics' answer to `decision`, searched as the settings allow.
    fn heuristic(
        &mut self,
        decision: &Decision,
        engine: &Engine,
        key: u64,
        pending: bool,
    ) -> Answer {
        let mut search = Search::new(self.seat, self.settings, key).capped(self.cap);
        let world;
        // Every level: the real table's hidden cards and coming coins are not the seat's to know.
        let engine = if pending && looks_ahead(engine, decision) {
            let mut redealt = engine.clone();
            redealt.redeal(self.seat, key);
            world = redealt;
            &world
        } else {
            engine
        };
        match &decision.kind {
            DecisionKind::Loop(options) => {
                loop_answer::loop_answer_in(engine.state(), self.seat, options)
            }
            DecisionKind::Priority(options) if pending => {
                if self.played.len() >= TURN_PLAYS {
                    return Answer::Priority(PriorityAction::Pass);
                }
                let mut held = self.held(engine);
                let mut play = priority::plan_priority(&mut search, engine, options, &held);
                self.standing = Some(Answer::Priority(play.clone()));
                while self.undone(engine, &Answer::Priority(play.clone()), key) {
                    held.push(play);
                    let mut again = Search::new(self.seat, self.settings, key).capped(self.cap);
                    play = priority::plan_priority(&mut again, engine, options, &held);
                }
                if play != PriorityAction::Pass {
                    self.played.push(play.clone());
                }
                Answer::Priority(play)
            }
            DecisionKind::DeclareAttackers(options) if pending => {
                let attack = combat::plan_attack(&mut search, engine, options);
                charge::declared(&search, engine, options, &attack)
            }
            DecisionKind::DeclareBlockers(options) if pending => {
                Answer::DeclareBlockers(combat::plan_blocks(&mut search, engine, options))
            }
            DecisionKind::AssignDamage(options) => Answer::AssignDamage(combat::assign_damage(
                &Seen::new(engine.state(), self.seat),
                options,
            )),
            DecisionKind::PayMana(options) if options.auto_available => {
                let seen = Seen::new(engine.state(), self.seat);
                Answer::PayMana(purse::payment(engine, &seen, options))
            }
            // Only a mana ability that does more than add mana (Vexing Puzzlebox) pays the rest: it is activated first.
            DecisionKind::PayMana(options) if !options.announced.is_empty() => {
                Answer::PayMana(PayChoice::Activate(options.announced[0]))
            }
            DecisionKind::ChooseTargets(options) if pending => {
                Self::searched_targets(&mut search, engine, options, self.settings.targets)
            }
            DecisionKind::Mulligan(_)
            | DecisionKind::BottomCards(_)
            | DecisionKind::Discard(_)
            | DecisionKind::Scry(_) => choices::quick_choice(engine, decision, &mut self.random),
            DecisionKind::YesNo(_)
            | DecisionKind::ChooseMode(_)
            | DecisionKind::ChooseNumber(_)
            | DecisionKind::ChooseName(_)
            | DecisionKind::ChooseOption(_)
            | DecisionKind::ChooseCards(_)
            | DecisionKind::ChooseCosts(_)
            | DecisionKind::DivideAmount(_)
            | DecisionKind::OrderTriggers(_)
            | DecisionKind::ChooseReplacement(_)
            | DecisionKind::OrderCards(_)
                if pending =>
            {
                choices::searched_choice(&mut search, engine, decision, &mut self.random)
            }
            _ => search.quick(engine, decision),
        }
    }
}

/// Whether the answer to `decision` may come from a simulation, and so from a table whose hidden cards are redealt: not in
/// a window the seat always passes or has no play for, for a payment that pays itself or for damage it deals out.
fn looks_ahead(engine: &Engine, decision: &Decision) -> bool {
    match &decision.kind {
        DecisionKind::Priority(options) => {
            priority::has_plays(&Seen::new(engine.state(), decision.player), options)
        }
        DecisionKind::PayMana(options) => !options.auto_available,
        DecisionKind::AssignDamage(_) => false,
        _ => true,
    }
}

impl HeuristicBot {
    /// The seat's targets: the likeliest `most` single targets simulated through resolution, or the likeliest set when
    /// more than one is wanted.
    fn searched_targets(
        search: &mut Search,
        engine: &Engine,
        options: &mtg_engine::choose::TargetOptions,
        most: usize,
    ) -> Answer {
        let seen = Seen::new(engine.state(), search.seat());
        if let Some(target) = volley::aimed(&seen, options) {
            return targets::target_answer(options, vec![target]);
        }
        let mut sets = targets::target_sets(&seen, options);
        if !sets.is_empty() {
            let fallback = sets[0].clone();
            if sets.len() == 1 {
                return sets.swap_remove(0);
            }
            return search
                .best(engine, sets, choices::moment(engine))
                .map_or(fallback, |(answer, _)| answer);
        }
        let ranked = targets::rank_targets(&seen, options);
        let wanted = options.min.max(1) as usize;
        // A player the ranking puts behind the creatures may be one the spell kills.
        let face = |target: &Target| {
            follows(Rule::Faces)
                && matches!(target, Target::Player(player) if !seen.is_teammate(*player))
        };
        let tries: Vec<Answer> = if wanted == 1 {
            let (likely, others) = ranked.split_at(most.max(2).min(ranked.len()));
            likely
                .iter()
                .chain(others.iter().filter(|target| face(target)))
                .map(|target| targets::target_answer(options, vec![*target]))
                .collect()
        } else {
            vec![targets::target_answer(
                options,
                ranked.iter().copied().take(wanted).collect(),
            )]
        };
        let fallback = tries
            .first()
            .cloned()
            .unwrap_or_else(|| targets::target_answer(options, Vec::new()));
        if tries.len() < 2 {
            return fallback;
        }
        search
            .best(engine, tries, choices::moment(engine))
            .map_or(fallback, |(answer, _)| answer)
    }

    /// The answer most of [`Settings::votes`] redealt worlds give to `decision`, each searched as a single world; a
    /// tie goes to the answer found first. The budget share scales the worlds.
    fn voted(&mut self, decision: &Decision, engine: &Engine) -> Answer {
        // In range: at most the votes.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let worlds = ((f64::from(self.settings.votes) * self.budget).round() as u32).max(1);
        let mut tally: Vec<(Answer, u32)> = Vec::new();
        for world in 0..worlds {
            let mut voter = self.clone();
            voter.settings.votes = 1;
            voter.settings.fair = true;
            voter.asked = self.asked.wrapping_mul(64).wrapping_add(u64::from(world));
            let answer = voter.answer(decision, engine);
            match tally.iter_mut().find(|(held, _)| *held == answer) {
                Some((_, count)) => *count += 1,
                None => tally.push((answer, 1)),
            }
        }
        let mut best: Option<(Answer, u32)> = None;
        for (answer, count) in tally {
            if best.as_ref().is_none_or(|(_, held)| count > *held) {
                best = Some((answer, count));
            }
        }
        let answer = best.map_or(Answer::Priority(PriorityAction::Pass), |(answer, _)| answer);
        if let Answer::Priority(play) = &answer
            && *play != PriorityAction::Pass
        {
            self.played.push(play.clone());
        }
        answer
    }

    /// The tree search's answer to a decision that matters ([`Deep`]): the heuristic answer first among the
    /// candidates ([`deep::candidates`]), then [`deep::ismcts`]; the heuristic answer alone when there is nothing to
    /// choose between.
    fn deep_answer(
        &mut self,
        decision: &Decision,
        engine: &Engine,
        deep: Deep,
        key: u64,
    ) -> Answer {
        let before = self.played.clone();
        let (prior, answers) = self.roots(decision, engine, key);
        if answers.is_empty() {
            return prior;
        }
        let seen = Seen::new(engine.state(), self.seat);
        let importance = clock::importance(&seen, decision);
        // An untimed search keeps its whole count, so its answers replay as before; a paced one shares its work as the
        // clock does.
        let share = if deep.time.is_some() || deep.work.is_some() {
            self.budget * clock::board_share(seen.battlefield().len())
        } else {
            self.budget
        };
        let budget =
            clock::Budget::new(self.started, deep.iterations, deep.time, importance, share)
                .with_work(deep.work, importance, share);
        if budget.iterations == 0 {
            return self.settled(before, prior);
        }
        let window = priority::window(&seen);
        let costs = self.costs(engine, &answers, key);
        // Spending interaction the heuristics keep, and attacks at a table of more than two (whom to pressure) turn on
        // what rollouts see least: the search must win those by the guard too.
        let reactive = matches!(&prior, Answer::Priority(PriorityAction::Pass))
            && matches!(
                window,
                priority::Window::Response | priority::Window::Combat | priority::Window::EndStep
            );
        let crowded =
            matches!(decision.kind, DecisionKind::DeclareAttackers(_)) && seen.alive().len() > 2;
        let deep = if reactive || crowded {
            Deep {
                trust: deep.trust + deep.guard,
                ..deep
            }
        } else {
            deep
        };
        let chosen = deep::ismcts(
            engine,
            self.seat,
            &answers,
            &costs,
            deep,
            self.settings.weights,
            key,
            budget,
            &mut self.history,
        )
        .unwrap_or_else(|| prior.clone());
        // An attack that dies to the crack back, when the heuristic's does not, is vetoed: the rollouts' opponents
        // attack too timidly to show it.
        let chosen = match (&chosen, &prior) {
            (Answer::DeclareAttackers(attack), Answer::DeclareAttackers(kept))
                if exposed(&seen, attack) && !exposed(&seen, kept) =>
            {
                prior.clone()
            }
            // What a permanent does over many turns shows in no rollout: one that has no reason to wait is cast.
            (Answer::Priority(PriorityAction::Pass), Answer::Priority(play))
                if follows(Rule::Late) && priority::its_moment(&seen, window, play) =>
            {
                prior.clone()
            }
            _ => chosen,
        };
        deep::count_search(chosen != prior);
        self.played = before;
        if let Answer::Priority(play) = &chosen
            && *play != PriorityAction::Pass
        {
            self.played.push(play.clone());
        }
        chosen
    }

    /// The heuristic answer to `decision` and what the tree search chooses among, that answer first; nothing to choose
    /// among when it is the only one worth trying.
    pub fn roots(
        &mut self,
        decision: &Decision,
        engine: &Engine,
        key: u64,
    ) -> (Answer, Vec<Answer>) {
        let held = self.held(engine);
        let full = self.played.len() >= TURN_PLAYS;
        let prior = self.heuristic(decision, engine, key, true);
        self.standing = Some(prior.clone());
        if full {
            return (prior, Vec::new());
        }
        let mut answers = deep::candidates(
            engine,
            self.seat,
            decision,
            &held,
            self.settings.forecasts,
            self.settings.targets,
        );
        if answers.is_empty() {
            return (prior, answers);
        }
        answers.retain(|answer| *answer != prior);
        answers.retain(|answer| !self.undone(engine, answer, key));
        answers.insert(0, prior.clone());
        let answers = deep::distinct(engine, answers);
        (prior, answers)
    }

    /// Whether `answer` activates an ability on an empty stack that leaves the table as it is once it has resolved, in
    /// every one of a few worlds whose hidden cards are redealt.
    fn undone(&self, engine: &Engine, answer: &Answer, key: u64) -> bool {
        let Answer::Priority(PriorityAction::Activate(ability)) = answer else {
            return false;
        };
        let rule = rules::printed(&Seen::new(engine.state(), self.seat), *ability);
        if !follows(Rule::Undone)
            || !engine.state().stack().is_empty()
            || rule.is_some_and(|rule| rules::any(rule.effects(), &rules::shows))
        {
            return false;
        }
        (0..WORLDS).all(|nth| {
            let mut world = engine.clone();
            world.redeal(self.seat, key.wrapping_add(nth));
            Search::new(self.seat, self.settings, key)
                .play_out(world.clone(), answer.clone(), Horizon::Settle)
                .is_some_and(|(_, done)| {
                    table::same_table(&world, &done, self.seat)
                        || table::crewed_again(&world, &done, self.seat, ability.object)
                })
        })
    }

    /// What the policy charges each of `answers` for what the evaluation does not see: mana kept for held interaction,
    /// a target on the wrong side, an answer spent before a combo is whole, less the bonus of a ramp and of the card of a
    /// combo a counter denies.
    pub fn costs(&self, engine: &Engine, answers: &[Answer], key: u64) -> Vec<f64> {
        let seen = Seen::new(engine.state(), self.seat);
        let window = priority::window(&seen);
        let mut ramp = Search::new(self.seat, self.settings, key);
        // The ramp bonus is simulated in a world whose hidden cards are redealt, so it reads nothing the seat cannot see.
        let mut world = engine.clone();
        if window == priority::Window::Main {
            world.redeal(self.seat, key);
        }
        answers
            .iter()
            .map(|answer| match answer {
                Answer::Priority(play) => {
                    priority::hold_cost(&self.settings, &seen, window, play)
                        + aim::misaim_cost(&seen, play)
                        + combo::plan::early(&seen, window, play)
                        - combo::plan::denies(&seen, play)
                        - priority::ramp_bonus(&mut ramp, &world, window, play)
                }
                _ => 0.0,
            })
            .collect()
    }
}

/// What a seat does whose brain was given up before it answered: it passes, attacks and blocks as little as the rules
/// allow, and answers anything else by chance.
pub fn given_up(decision: &Decision) -> Answer {
    match &decision.kind {
        DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
        DecisionKind::DeclareAttackers(options) => Answer::DeclareAttackers(options.legal_attack()),
        DecisionKind::DeclareBlockers(options) => Answer::DeclareBlockers(options.legal_blocks()),
        _ => RandomBot::new(7, 1).choose(decision),
    }
}

/// `attack` as far as the engine takes it: a taxed attack loses its last creatures until what is left can be paid for (an
/// attacker taps before its mana could pay); `declared` makes the answer of it.
fn taken_attack(
    table: Option<&Engine>,
    decision: &Decision,
    options: &mtg_engine::decision::AttackOptions,
    mut attack: combat::Attack,
    declared: impl Fn(combat::Attack) -> Answer,
) -> combat::Attack {
    let Some(engine) = table.filter(|engine| engine.decision() == Some(decision)) else {
        return attack;
    };
    while !options.cost_of(&attack).symbols().is_empty() {
        let answer = declared(attack.clone());
        if crate::bot::apply_answer(&mut engine.clone(), decision, answer).is_ok() {
            return attack;
        }
        let spare = attack
            .iter()
            .rposition(|(attacker, _)| !options.required.contains(attacker));
        let Some(at) = spare else {
            return options.legal_attack();
        };
        attack.remove(at);
    }
    if options.accepts(&attack) {
        attack
    } else {
        options.legal_attack()
    }
}

/// Whether `attack` loses the seat the game to the opponents' next attack without winning it first.
fn exposed(seen: &Seen<'_>, attack: &combat::Attack) -> bool {
    !combat::lethal(seen, attack) && combat::crack_back(seen, attack) >= seen.life(seen.seat())
}

impl HeuristicBot {
    /// Begins a decision asked at `started`.
    fn begin(&mut self, started: Instant, table: Option<&Engine>) {
        let laid = table.map_or(0, |engine| engine.state().zone(Zone::Battlefield).len());
        self.started = started;
        self.cap = clock::cap_on(started, laid);
    }

    /// The answer of the heuristics and searches within the time of a decision: a timed brain stops every loop of its search
    /// at the decision cap, one without a clock after so much work ([`clock::WORK`]), and a step under way then is given up
    /// too.
    fn within_time(&mut self, decision: &Decision, engine: &Engine) -> Answer {
        self.standing = None;
        let (stop, halt) = if self.settings.time.is_some() {
            (clock::Stop::at(self.cap), Halt::at(self.cap))
        } else {
            let most = halt::spent() + clock::WORK;
            (
                clock::Stop::after(most),
                Halt::after(most + clock::SIMULATION_WORK),
            )
        };
        let thought = halt::caught(|| {
            halt::until(halt, || {
                clock::stopping(stop, || self.answer(decision, engine))
            })
        });
        thought.unwrap_or_else(|| self.cut_short(decision, engine))
    }

    /// The answer to `decision` when its time ended inside one step of the thought: the best found so far, else what the
    /// rules require ([`given_up`]).
    fn cut_short(&mut self, decision: &Decision, engine: &Engine) -> Answer {
        let found = self.standing.take().or_else(|| match &decision.kind {
            DecisionKind::DeclareAttackers(options) => {
                let seen = Seen::new(engine.state(), self.seat);
                let most = Halt::after(halt::spent() + clock::SIMULATION_WORK);
                halt::caught(|| halt::until(most, || combat::swarm(&seen, options)))
                    .flatten()
                    .map(Answer::DeclareAttackers)
            }
            _ => None,
        });
        let answer = found.unwrap_or_else(|| given_up(decision));
        if let Answer::Priority(play) = &answer
            && *play != PriorityAction::Pass
            && self.played.last() != Some(play)
        {
            self.played.push(play.clone());
        }
        answer
    }

    /// Plays `answer` with the plays of this turn back at `before`.
    fn settled(&mut self, before: Vec<PriorityAction>, answer: Answer) -> Answer {
        self.played = before;
        if let Answer::Priority(play) = &answer
            && *play != PriorityAction::Pass
        {
            self.played.push(play.clone());
        }
        answer
    }
}

impl SeatBrain for HeuristicBot {
    fn set_budget(&mut self, share: f64) {
        self.budget = share.clamp(0.0, 1.0);
    }

    fn set_asked(&mut self, at: Instant) {
        self.next_asked = Some(at);
    }

    fn set_lists(&mut self, open: &[PlayerId]) {
        self.lists = open.to_vec();
    }

    fn holds_priority(&self) -> bool {
        self.script.replies()
    }

    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        self.begin(self.next_asked.unwrap_or_else(Instant::now), table);
        self.next_asked = None;
        // An answer that was halted may have left the quick ones.
        self.settings = self.level;
        if let Some(engine) = table.filter(|engine| engine.decision() == Some(decision))
            && let Some(answer) = self.together.given(engine, self.seat)
        {
            self.again.note(engine, decision, &answer);
            return answer;
        }
        let answer = match table {
            Some(engine) => self.within_time(decision, engine),
            None => self.random.choose(decision),
        };
        if let Some(engine) = table {
            self.again.note(engine, decision, &answer);
            if engine.decision() == Some(decision) {
                self.together.note(engine, self.seat, &answer);
                // A seat in the middle of its own combo may wait for one of them.
                if answer == Answer::Priority(PriorityAction::Pass) && self.script.is_over() {
                    self.together.note_pass(engine, self.seat);
                }
            }
        }
        self.payable(decision, answer, table)
    }
}
