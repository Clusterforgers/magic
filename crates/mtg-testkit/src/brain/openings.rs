//! What a play opens: the cards that the mana it made or the leave it gives lets the seat cast next.

use mtg_cards::modify::Duration;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::zones::Zone;

use super::aside;
use super::knobs::{Rule, follows};
use super::priority::Window;
use super::seen::Seen;
use super::sim::{Horizon, Outcome, Search};
use super::threat;

/// What a spell that makes mana must gain beyond the margin with what its mana casts: two cards are spent, and one
/// answer meets both.
pub(super) const RITUAL: f64 = 1.0;

/// Cards tried with the mana a spell made or the leave a play gives.
const PAID_FOR: usize = 3;

/// The best outcome of casting with the mana `play` made, in the game `after` it, a permanent out of reach before; `None`
/// when `play` is no spell that made any.
pub(super) fn paid_for(
    search: &mut Search,
    engine: &Engine,
    play: &PriorityAction,
    after: &mut Engine,
) -> Option<Outcome> {
    let seat = search.seat();
    let pool = |engine: &Engine| {
        let player = engine.state().player(seat);
        player.map_or(0, |player| player.mana().total())
    };
    if !matches!(play, PriorityAction::CastSpell(_))
        || !follows(Rule::Rituals)
        || pool(after) <= pool(engine)
    {
        return None;
    }
    after.read_all();
    let seen = Seen::new(after.state(), seat);
    let mut casts = newly_castable(engine, after, seat);
    casts.retain(|id| aside::stands_alone(&seen, *id));
    best_cast(search, after, casts)
}

/// The best outcome of casting a card that lies outside the hand and that the play which led to `after` lets the seat
/// cast; `None` when there is none.
pub(super) fn permitted(
    search: &mut Search,
    engine: &Engine,
    window: Window,
    after: &mut Engine,
) -> Option<Outcome> {
    if window != Window::Main || !follows(Rule::Permits) || !after.state().stack().is_empty() {
        return None;
    }
    let seat = search.seat();
    after.read_all();
    let mut casts = newly_castable(engine, after, seat);
    let hand = after.state().zone(Zone::Hand(seat));
    casts.retain(|id| !hand.contains(id));
    best_cast(search, after, casts)
}

/// The cards `seat` may cast in `after` and not in `engine`.
fn newly_castable(engine: &Engine, after: &Engine, seat: PlayerId) -> Vec<ObjectId> {
    let before = castable(engine, seat);
    let mut now = castable(after, seat);
    now.retain(|id| !before.contains(id));
    now
}

/// The cards `seat` may cast in `engine`; none unless it has priority.
fn castable(engine: &Engine, seat: PlayerId) -> Vec<ObjectId> {
    match engine.decision() {
        Some(asked) if asked.player == seat => match &asked.kind {
            DecisionKind::Priority(options) => options.castable.clone(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The best outcome of casting one of `casts` in `game`, the [`PAID_FOR`] costliest of them tried.
fn best_cast(search: &mut Search, game: &Engine, mut casts: Vec<ObjectId>) -> Option<Outcome> {
    let seen = Seen::new(game.state(), search.seat());
    casts.sort_by_key(|id| (std::cmp::Reverse(seen.mana_value(*id)), *id));
    casts
        .into_iter()
        .take(PAID_FOR)
        .filter_map(|id| {
            let cast = Answer::Priority(PriorityAction::CastSpell(id));
            search.outcome(game, cast, Horizon::Settle)
        })
        .reduce(|best, next| if next.score > best.score { next } else { best })
}

/// What a card the seat may play from exile is worth beside one in its hand: it is lost when it is not played in time.
const EXILED: f64 = 1.6;

/// What the cards that `after` lets the seat play from exile, and `engine` does not, are worth to it: those the mana
/// it has left, and a turn's more when they stay that long, can pay for.
pub(super) fn from_exile(window: Window, engine: &Engine, after: &Engine, seat: PlayerId) -> f64 {
    if window != Window::Main || !follows(Rule::FromExile) {
        return 0.0;
    }
    let playable = |engine: &Engine, id| {
        let mut plays = mtg_engine::standing::plays_from_exile(engine.state(), id).into_iter();
        plays.find(|play| play.player == seat)
    };
    let seen = Seen::new(after.state(), seat);
    let bodies = seen.bodies();
    let pool = after
        .state()
        .player(seat)
        .map_or(0, |player| player.mana().total());
    let mut now = threat::open_mana(&seen, &bodies) + pool;
    let lands = bodies
        .iter()
        .filter(|body| body.controller == seat && body.is_land());
    let mut later = u32::try_from(lands.count()).unwrap_or(u32::MAX);
    let mut cards: Vec<(u32, bool)> = after
        .state()
        .zone(Zone::Exile)
        .iter()
        .filter(|id| playable(engine, **id).is_none())
        .filter_map(|id| {
            let play = playable(after, *id)?;
            let cost = if play.free { 0 } else { seen.mana_value(*id) };
            let ends = matches!(play.duration, Some(Duration::UntilEndOfTurn));
            Some((cost, ends))
        })
        .collect();
    cards.sort_unstable();
    let mut worth = 0.0;
    for (cost, ends) in cards {
        if cost <= now {
            now -= cost;
        } else if !ends && cost <= later {
            later -= cost;
        } else {
            continue;
        }
        worth += EXILED;
    }
    worth
}

/// What the cards outside the hand are worth that an answer to `engine` lets `seat` cast in its main phase `after` it.
pub(super) fn left_open(engine: &Engine, after: &mut Engine, seat: PlayerId) -> f64 {
    let state = after.state();
    let more = state.rule_effects().len() > engine.state().rule_effects().len()
        || state.zone(Zone::Exile).len() > engine.state().zone(Zone::Exile).len();
    if !more || !follows(Rule::Permits) || !in_main(after, seat) {
        return 0.0;
    }
    let exiled = from_exile(Window::Main, engine, after, seat);
    if exiled > 0.0 {
        return exiled;
    }
    after.read_all();
    let hand = after.state().zone(Zone::Hand(seat));
    let open = castable(after, seat);
    if open.iter().any(|id| !hand.contains(id)) {
        EXILED
    } else {
        0.0
    }
}

/// Whether `seat` stands in its own main phase with an empty stack.
fn in_main(engine: &Engine, seat: PlayerId) -> bool {
    let state = engine.state();
    state.is_active(seat) && state.stack().is_empty() && state.turn().step().is_main()
}

/// The best the seat makes of the `outcome` of an answer in its main phase with the mana that floats or the cards that lie
/// open outside its hand in the game `after` it: what it casts next counts.
pub(super) fn next_cast(search: &mut Search, outcome: &Outcome, after: &mut Engine) -> f64 {
    let seat = search.seat();
    if !follows(Rule::Permits) || !in_main(after, seat) {
        return outcome.score;
    }
    after.read_all();
    let floats = after.state().player(seat);
    let floats = floats.is_some_and(|player| player.mana().total() > 0);
    let casts = castable(after, seat);
    let hand = after.state().zone(Zone::Hand(seat));
    if !floats && casts.iter().all(|id| hand.contains(id)) {
        return outcome.score;
    }
    let best = best_cast(search, after, casts);
    best.map_or(outcome.score, |best| best.score.max(outcome.score))
}
