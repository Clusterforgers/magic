//! What the seat does with priority: the land that makes the most of its hand, then the play whose simulated outcome
//! beats passing, in the windows where acting pays.

use mtg_cards::ability::{Ability, LoyaltyCost};
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Pred, Ref};
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::abilities::{AbilityRef, AbilitySource};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction, PriorityOptions};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameState};

use super::aim;
use super::aside;
use super::combo;
use super::eval::{life_value, player_standing};
use super::knobs::{Rule, follows};
use super::needs::Needs;
use super::openings::{RITUAL, from_exile, paid_for, permitted};
use super::rules;
use super::searches;
use super::seen::{Body, Seen};
use super::sim::{Horizon, Search, Settings};
use super::table::alike;
use super::threat;
use super::tried;
use super::untold;
use crate::bot::apply_answer;

/// When the seat acts at priority, if at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    /// Its own main phase on an empty stack: lands, spells and abilities.
    Main,
    /// An opposing spell or ability is on top of the stack: responses.
    Response,
    /// Combat once creatures attack the seat's team or blockers are declared: tricks and removal, judged through the
    /// combat damage.
    Combat,
    /// An opponent's end step: what lasts beyond the turn.
    EndStep,
    /// Any other time: the seat passes.
    Idle,
}

/// The window the seat stands in when it has priority in `engine`.
pub fn window(seen: &Seen<'_>) -> Window {
    let turn = seen.turn();
    let ours = seen.is_active(seen.seat());
    let stack = seen.stack();
    if let Some(top) = stack.last() {
        // In its own turn the seat answers a trigger only when it is aimed at it, and before its main phase a spell too:
        // the mana is worth more once the stack is empty.
        let early = matches!(turn.step(), Step::Untap | Step::Upkeep | Step::Draw);
        let trigger = || {
            let object = seen.state().object(*top);
            object.is_some_and(|object| object.ability().is_some())
        };
        if ours && follows(Rule::SpareMana) && (early || trigger()) && !aimed_at_us(seen, *top) {
            return Window::Idle;
        }
        return if seen.controller(*top).is_some_and(|p| !seen.is_teammate(p)) {
            Window::Response
        } else {
            Window::Idle
        };
    }
    match turn.step() {
        Step::Main1 | Step::Main2 if ours => Window::Main,
        Step::DeclareBlockers => Window::Combat,
        Step::DeclareAttackers if !ours => Window::Combat,
        Step::End if !ours => Window::EndStep,
        _ => Window::Idle,
    }
}

/// Whether the spell or ability `id` on the stack targets the seat's side.
fn aimed_at_us(seen: &Seen<'_>, id: ObjectId) -> bool {
    seen.state().object(id).is_some_and(|object| {
        let targets = &object.choices().targets;
        targets
            .iter()
            .flatten()
            .any(|target| aim::own(seen, *target))
    })
}

/// Whether the seat has a play or a land to weigh in this window; without one it passes, whatever the table looks like.
pub fn has_plays(seen: &Seen<'_>, options: &PriorityOptions) -> bool {
    match window(seen) {
        Window::Idle => false,
        Window::Main if !land_plays(seen, options).is_empty() => true,
        _ => !plays(seen, options).is_empty(),
    }
}

/// The plays the seat may make now, likeliest worth first (the costliest spells).
pub fn plays(seen: &Seen<'_>, options: &PriorityOptions) -> Vec<PriorityAction> {
    let mut casts: Vec<ObjectId> = options.castable.clone();
    casts.sort_by_key(|id| std::cmp::Reverse(seen.mana_value(*id)));
    let mut plays: Vec<PriorityAction> = casts.into_iter().map(PriorityAction::CastSpell).collect();
    plays.extend(
        options
            .abilities
            .iter()
            .copied()
            // A payment uses these when it needs their mana.
            .filter(|ability| !seen.payment_mana(*ability))
            .map(PriorityAction::Activate),
    );
    plays.extend(
        options
            .turnable
            .iter()
            .copied()
            .map(PriorityAction::TurnFaceUp),
    );
    plays.extend(
        options
            .unlockable
            .iter()
            .map(|door| PriorityAction::UnlockDoor(door.card, door.face)),
    );
    if follows(Rule::Aside) {
        let prepared = options.faces.iter().filter(|face| face.prepared);
        plays.extend(prepared.map(|face| PriorityAction::CastPrepared(face.card)));
        let paid = options.r114_payable.iter();
        plays.extend(paid.map(|paid| PriorityAction::R114PayToDo(paid.effect)));
    }
    if follows(Rule::Relief) {
        let endable = options.endable.iter();
        plays.extend(endable.map(|ends| PriorityAction::EndEffect(ends.effect)));
        let ignorable = options.ignorable.iter();
        plays.extend(ignorable.map(|paid| PriorityAction::IgnoreEffect(paid.object)));
    }
    if options.companion {
        plays.push(PriorityAction::BringCompanion);
    }
    plays.retain(|play| {
        let sweeps = matches!(play, PriorityAction::CastSpell(id) if wipes_own(seen, *id));
        if sweeps {
            tried::refuse(play, "sweeps the own side", 1.0);
        }
        !super::spotlight::held_back(seen, play)
            && !super::satchel::holds(seen, options, play)
            && !sweeps
    });
    plays
}

/// Whether the spell `id` sweeps every creature away while the seat's team has more power on the table than all its
/// opponents together and does not lose to their next attacks.
fn wipes_own(seen: &Seen<'_>, id: ObjectId) -> bool {
    let sweeps = follows(Rule::OwnWipe)
        && seen.card(id).is_some_and(|card| {
            !threat::traits(card).permanent && card.rules.iter().any(|rule| sweeps_all(rule))
        });
    if !sweeps {
        return false;
    }
    let (mut ours, mut theirs) = (0, 0);
    for body in seen.bodies().iter().filter(|body| body.is_creature()) {
        if seen.is_teammate(body.controller) {
            ours += body.strength().max(0);
        } else {
            theirs += body.strength().max(0);
        }
    }
    ours > theirs && super::combat::crack_back(seen, &Vec::new()) < seen.life(seen.seat())
}

/// Whether `rule` is a spell without a target that destroys, exiles or burns creatures of every kind and side.
fn sweeps_all(rule: &Ability) -> bool {
    let Ability::Spell { targets, .. } = rule else {
        return false;
    };
    targets.is_empty()
        && !rules::any(rule.effects(), &|effect| {
            matches!(effect, Effect::Modal { .. })
        })
        && rules::any(rule.effects(), &|effect| match rules::removed(effect) {
            Some(Ref::Each(hit)) => {
                rules::asks(hit, &|pred| *pred == Pred::Type(CardType::Creature))
                    && !rules::names(hit, &spares)
            }
            _ => false,
        })
}

/// Whether `pred` leaves a side or a kind of creature alone.
fn spares(pred: &Pred) -> bool {
    matches!(
        pred,
        Pred::ControlledBy(_)
            | Pred::Subtype(_)
            | Pred::SharesSubtype(_)
            | Pred::SharesCreatureTypeWithEach(_)
            | Pred::SharesColor(_)
            | Pred::Color(_)
            | Pred::Colorless
            | Pred::ChosenColor
            | Pred::ChosenSubtype
            | Pred::HasKeyword(_)
            | Pred::HasKeywordNamed(_)
    )
}

/// The land to play: the one after which the seat can cast the most of its hand (by mana value), the first on a tie.
pub fn choose_land(engine: &Engine, lands: &[ObjectId]) -> Option<PriorityAction> {
    let decision = engine.decision()?;
    let seat = decision.player;
    let mut best: Option<(u32, PriorityAction)> = None;
    let mut names: Vec<String> = Vec::new();
    for land in lands {
        let name = engine
            .state()
            .object(*land)
            .map_or_default(|object| object.card().name.clone());
        if names.contains(&name) {
            continue;
        }
        names.push(name);
        let action = PriorityAction::PlayLand(*land);
        let mut sim = engine.clone();
        if apply_answer(&mut sim, decision, Answer::Priority(action.clone())).is_err() {
            continue;
        }
        let seen = Seen::new(sim.state(), seat);
        let reach = match sim.decision().map(|d| &d.kind) {
            Some(DecisionKind::Priority(after)) => after
                .castable
                .iter()
                .map(|id| 1 + 2 * seen.mana_value(*id))
                .sum(),
            _ => 0,
        };
        if best.as_ref().is_none_or(|(held, _)| reach > *held) {
            best = Some((reach, action));
        }
    }
    best.map(|(_, action)| action)
}

/// Lands out from which one more is worth no more than a card.
const SETTLED: usize = 5;

/// Whether the front of `card` is a spell.
fn is_spell(card: &mtg_cards::CardDefinition) -> bool {
    !card.types.contains(&mtg_core::card::CardType::Land)
}

/// Whether the card `id` in hand can be cycled.
fn turns_over(seen: &Seen<'_>, id: ObjectId) -> bool {
    let of = mtg_engine::ability_reader::abilities_of(seen.state(), id);
    of.iter().any(|(_, rule)| aside::turns_over(rule))
}

/// The lands the seat may play: `options.playable_lands`, and the land on another side of a card, one that is a spell on
/// its front only while the lands out do not pay for what else the seat holds.
pub(super) fn land_plays(seen: &Seen<'_>, options: &PriorityOptions) -> Vec<PriorityAction> {
    let lands = options.playable_lands.iter().copied();
    let mut plays: Vec<PriorityAction> = lands.map(PriorityAction::PlayLand).collect();
    if !follows(Rule::LandFaces) {
        return plays;
    }
    let out = Needs::of(seen).out;
    for face in options
        .faces
        .iter()
        .filter(|face| face.land && face.face != 0)
    {
        let land = seen
            .card(face.card)
            .is_some_and(|card| card.types.contains(&mtg_core::card::CardType::Land));
        if land || out < SETTLED.max(dearest_card(seen, Some(face.card))) {
            plays.push(PriorityAction::PlayLandFace(face.card, face.face));
        }
    }
    plays
}

/// How lands compare: stays on the table, casts reached, a colour lacked, no other use in hand, enters tapped.
type LandKey = (bool, u32, bool, bool, bool);

/// The land to play as the seat thinks a turn ahead: one that stays on the table, then the one after which it can cast
/// the most, then a colour its cards lack, then one that enters tapped while nothing is lost by it.
fn best_land(
    search: &mut Search,
    engine: &Engine,
    lands: &[PriorityAction],
) -> Option<PriorityAction> {
    let decision = engine.decision()?;
    let seen = Seen::new(engine.state(), search.seat());
    let needs = Needs::of(&seen);
    let mut best: Option<(LandKey, PriorityAction)> = None;
    let mut names: Vec<(&str, u8)> = Vec::new();
    for play in lands {
        let (land, face) = match play {
            PriorityAction::PlayLand(land) => (land, 0),
            PriorityAction::PlayLandFace(land, face) => (land, *face),
            _ => continue,
        };
        // A land exiled face down is played unread.
        let card = seen.card(*land);
        let name = card.map_or("", |card| card.name.as_str());
        if !name.is_empty() && names.contains(&(name, face)) {
            continue;
        }
        names.push((name, face));
        let action = Answer::Priority(play.clone());
        let mut played = engine.clone();
        if apply_answer(&mut played, decision, action.clone()).is_err() {
            continue;
        }
        let now = Seen::new(played.state(), search.seat());
        let reach = match played.decision().map(|d| &d.kind) {
            Some(DecisionKind::Priority(after)) => after
                .castable
                .iter()
                .map(|id| 1 + 2 * now.mana_value(*id))
                .sum(),
            _ => 0,
        };
        let on_table = |engine: &Engine| {
            let state = engine.state();
            let lies = |id: &&ObjectId| state.object(**id).is_some_and(|o| o.card().name == name);
            state.zone(Zone::Battlefield).iter().filter(lies).count()
        };
        let stays = card.is_none()
            || face != 0
            || search
                .played(engine, action, Horizon::Settle)
                .is_none_or(|(_, after)| on_table(&after) > on_table(engine));
        let tapped = now.body(*land).is_some_and(|body| body.tapped);
        let fixes = card.is_some_and(|card| needs.fixes(card));
        // One that is another card in hand waits for a plain one: a spell always, cycling past the first lands.
        let plain = !card.is_some_and(is_spell)
            && (needs.out < SETTLED || !follows(Rule::Cycles) || !turns_over(&seen, *land));
        let key = (stays, reach, fixes, plain, tapped);
        if best.as_ref().is_none_or(|(held, _)| key > *held) {
            best = Some((key, play.clone()));
        }
    }
    best.map(|(_, play)| play)
}

/// The seat's play at priority: a land in its main phase, else the play whose outcome beats passing by the knob `margin`
/// (and, outside combat, changes something that lasts beyond the turn), else a pass. `held` lists plays the seat will
/// not repeat this turn.
pub fn plan_priority(
    search: &mut Search,
    engine: &Engine,
    options: &PriorityOptions,
    held: &[PriorityAction],
) -> PriorityAction {
    let seen = Seen::new(engine.state(), search.seat());
    let window = window(&seen);
    let lands = if window == Window::Main {
        land_plays(&seen, options)
    } else {
        Vec::new()
    };
    if !lands.is_empty()
        && follows(Rule::Growing)
        && let Some(play) = grown_first(search, engine, &seen, options, held)
    {
        return play;
    }
    if !lands.is_empty()
        && let Some(land) = if follows(Rule::Lands) {
            best_land(search, engine, &lands)
        } else {
            choose_land(engine, &options.playable_lands)
        }
    {
        return land;
    }
    if window == Window::Idle {
        return PriorityAction::Pass;
    }
    if let Some(play) = super::volley::begun(search, engine, &seen, &options.castable) {
        return play;
    }
    let plays: Vec<PriorityAction> = plays(&seen, options)
        .into_iter()
        .filter(|play| {
            let again = held.contains(play);
            if again {
                tried::refuse(play, "was made this turn", 1.0);
            }
            !again
        })
        .collect();
    if plays.is_empty() {
        return PriorityAction::Pass;
    }
    let combat = window == Window::Combat;
    let horizon = if combat {
        Horizon::EndOfTurn
    } else if window == Window::Main && search.settings().lookahead {
        Horizon::NextTurn
    } else {
        Horizon::Settle
    };
    let follow_ups = window == Window::Main && search.settings().sequences;
    let Judged { mut play, cut } =
        judge_plays(search, engine, &seen, window, &plays, horizon, follow_ups);
    // What a permanent does over many turns shows in no look at the next one: it is judged by the table it makes.
    let late: Vec<PriorityAction> = if follows(Rule::Late) && horizon == Horizon::NextTurn {
        let last = |play: &&PriorityAction| its_moment(&seen, window, play);
        plays.iter().filter(last).cloned().collect()
    } else {
        Vec::new()
    };
    // The clock or the count ran out before every play was judged: judge them again until the stack settles, on a short
    // clock of its own, rather than pass for want of time; a walker with nothing judged still uses its first ability.
    if (cut || !late.is_empty()) && play == PriorityAction::Pass && window != Window::Combat {
        let mut quick = Search::new(search.seat(), search.settings().quick(), 0x51_E77E);
        let again = judge_plays(
            &mut quick,
            engine,
            &seen,
            window,
            if cut { &plays } else { &late },
            Horizon::Settle,
            false,
        );
        play = again.play;
        if again.cut && play == PriorityAction::Pass && window == Window::Main {
            play = super::sim::walker_play(&seen, options);
        }
    }
    // What grows as a land enters is cast before the land is searched for.
    if searches::now(&seen, window, &play) {
        let first = judged_quickly(search, engine, &seen, &searches::growing(&seen, &plays));
        if first != PriorityAction::Pass {
            play = first;
        }
    }
    CUTS.with(|cell| {
        let (judged, cuts, rescued) = cell.get();
        cell.set((
            judged + 1,
            cuts + u64::from(cut),
            rescued + u64::from(cut && play != PriorityAction::Pass),
        ));
    });
    play
}

/// The play among `plays` that beats a pass as the stack settles, judged on a short clock of its own; else a pass.
fn judged_quickly(
    search: &Search,
    engine: &Engine,
    seen: &Seen<'_>,
    plays: &[PriorityAction],
) -> PriorityAction {
    if plays.is_empty() {
        return PriorityAction::Pass;
    }
    let mut quick = Search::new(search.seat(), search.settings().quick(), 0x51_E77E);
    let horizon = Horizon::Settle;
    judge_plays(
        &mut quick,
        engine,
        seen,
        Window::Main,
        plays,
        horizon,
        false,
    )
    .play
}

/// The spell that leaves something which grows as a land enters, when the mana casts it without the land in hand.
fn grown_first(
    search: &Search,
    engine: &Engine,
    seen: &Seen<'_>,
    options: &PriorityOptions,
    held: &[PriorityAction],
) -> Option<PriorityAction> {
    let casts = options.castable.iter().copied();
    let plays: Vec<PriorityAction> = casts
        .map(PriorityAction::CastSpell)
        .filter(|play| !held.contains(play))
        .collect();
    let play = judged_quickly(search, engine, seen, &searches::growing(seen, &plays));
    (play != PriorityAction::Pass).then_some(play)
}

thread_local! {
    /// This thread's priority judgements, those the budget cut short and those of them that still found a play.
    static CUTS: std::cell::Cell<(u64, u64, u64)> = const { std::cell::Cell::new((0, 0, 0)) };
}

/// This thread's priority judgements since [`reset_cuts`]: (judged, cut short by the budget, cut but still played).
pub fn cuts() -> (u64, u64, u64) {
    CUTS.with(std::cell::Cell::get)
}

/// Clears this thread's [`cuts`].
pub fn reset_cuts() {
    CUTS.with(|cell| cell.set((0, 0, 0)));
}

/// Whether `seat` has a creature in `after` that could attack and could not in `before`: a crewed vehicle, an animated
/// land.
fn new_attacker(before: &Engine, after: &Engine, seat: mtg_core::ids::PlayerId) -> bool {
    let ready = |engine: &Engine| -> Vec<ObjectId> {
        let seen = Seen::new(engine.state(), seat);
        seen.bodies()
            .into_iter()
            .filter(|body| {
                body.controller == seat
                    && body.is_creature()
                    && !body.tapped
                    && !body.cant_attack
                    && !mtg_engine::keywords::summoning_sick(engine.state(), body.id)
            })
            .map(|body| body.id)
            .collect()
    };
    let had = ready(before);
    ready(after).iter().any(|id| !had.contains(id))
}

/// The most mana a card in the seat's hand (`but` one) or its commander costs: what a further mana source is still good for.
fn dearest_card(seen: &Seen<'_>, but: Option<ObjectId>) -> usize {
    let commanders = seen.state().zone(Zone::Command(seen.seat())).iter();
    seen.own_hand()
        .iter()
        .chain(commanders)
        .filter(|id| but != Some(**id))
        .map(|id| seen.mana_value(*id) as usize)
        .max()
        .unwrap_or(0)
}

/// Whether `play` spends mana the turn leaves over, so that it only has to lose nothing: an ability at an opponent's
/// end step, whose mana and permanents untap before they could be used again, and a card that finds others, there or
/// once the combat is over.
fn spare(seen: &Seen<'_>, window: Window, play: &PriorityAction) -> bool {
    match play {
        PriorityAction::Activate(ability) => {
            window == Window::EndStep
                || searches::now(seen, window, play)
                || (window == Window::Main && follows(Rule::Idle) && costs_nothing(seen, *ability))
        }
        PriorityAction::CastSpell(id) if follows(Rule::SpareMana) => {
            let late = window == Window::EndStep
                || (window == Window::Main && seen.turn().step() == Step::Main2);
            late && seen.card(*id).is_some_and(|card| {
                threat::interaction(card).is_none() && threat::traits(card).finds
            })
        }
        _ => false,
    }
}

/// Whether `play` is a planeswalker's ability that costs it no loyalty and leaves the seat in `after` with something
/// more, and no opponent with more of it than the seat: at a table of several a card for the seat and one for a single
/// opponent is a card ahead of all the others.
fn brings_as_much(seen: &Seen<'_>, after: &Engine, play: &PriorityAction) -> bool {
    let PriorityAction::Activate(ability) = play else {
        return false;
    };
    let free = matches!(
        rules::printed(seen, *ability),
        Some(Ability::Loyalty {
            cost: LoyaltyCost::Plus(_) | LoyaltyCost::Zero,
            ..
        })
    );
    if !free || !follows(Rule::Level) {
        return false;
    }
    let then = Seen::new(after.state(), seen.seat());
    let (bodies, left) = (seen.bodies(), then.bodies());
    let gain = |player| {
        let worth = |seen: &Seen<'_>, bodies: &[Body]| {
            player_standing(seen, player, bodies) + life_value(seen.life(player))
        };
        worth(&then, &left) - worth(seen, &bodies)
    };
    let own = gain(seen.seat());
    own > 0.0
        && seen
            .opponents()
            .into_iter()
            .all(|player| gain(player) <= own)
}

/// Whether `ability` takes nothing the turn could still use: a loyalty ability that removes no counters, and after the
/// combat the equip ability of an Equipment on nothing.
fn costs_nothing(seen: &Seen<'_>, ability: AbilityRef) -> bool {
    if let Some(Ability::Loyalty { cost, .. }) = rules::printed(seen, ability) {
        return matches!(cost, LoyaltyCost::Plus(_) | LoyaltyCost::Zero);
    }
    equipment(seen.state(), ability.object) == Some(false) && seen.turn().step() == Step::Main2
}

/// Whether the Equipment `object` is attached to something; `None` for anything else.
pub fn equipment(state: &GameState, object: ObjectId) -> Option<bool> {
    let object = state.object(object)?;
    let kinds = &object.card().subtypes;
    let held = object.permanent()?.attached_to().is_some();
    kinds
        .iter()
        .any(|kind| kind.0 == "Equipment")
        .then_some(held)
}

/// Mana sources past which another is a spare.
const SOURCES: usize = 8;

/// The worth of the permanent that `play` spends for a card or a land with mana that is left over, when it has no other
/// use: an artifact that does nothing else, or one that makes mana the seat no longer lacks.
fn cashed_in(seen: &Seen<'_>, window: Window, play: &PriorityAction) -> f64 {
    let late =
        window == Window::EndStep || (window == Window::Main && seen.turn().step() == Step::Main2);
    let PriorityAction::Activate(ability) = play else {
        return 0.0;
    };
    if !late || ability.source != AbilitySource::Printed || !follows(Rule::CashIn) {
        return 0.0;
    }
    let (Some(body), Some(card)) = (seen.body(ability.object), seen.card(ability.object)) else {
        return 0.0;
    };
    let spends = |rule: &Ability| {
        rules::gives_itself_up(rule)
            && rules::any(rule.effects(), &|effect| {
                rules::searches(effect) || rules::draws(effect)
            })
    };
    let mut held = card.rules.iter();
    let bodies = seen.bodies();
    let own = |other: &&super::seen::Body| {
        other.controller == seen.seat() && (other.is_land() || other.makes_mana)
    };
    let plenty = bodies.iter().filter(own).count() > SOURCES.max(dearest_card(seen, None) + 1);
    let idle = card
        .rules
        .get(ability.ability)
        .is_some_and(|rule| spends(rule))
        && held.all(|rule| spends(rule) || rule.is_mana_ability());
    if idle && !body.is_creature() && !body.is_land() && (plenty || !body.makes_mana) {
        super::eval::permanent_value(&body)
    } else {
        0.0
    }
}

/// The life below which the seat pays none for a play, whatever stands against it.
const LAST_LIFE: i32 = 5;

/// Whether the seat lost two life or more between `engine` and `after`, or below the life `stood` it has there when it
/// passes, no opponent more, and what is left does not outlast the opponents' next attacks.
fn pays_short_life(
    engine: &Engine,
    after: &Engine,
    seat: mtg_core::ids::PlayerId,
    stood: Option<i32>,
) -> bool {
    if !follows(Rule::ShortLife) {
        return false;
    }
    let (before, then) = (
        Seen::new(engine.state(), seat),
        Seen::new(after.state(), seat),
    );
    let paid = stood.unwrap_or(before.life(seat)) - then.life(seat);
    let dealt = before
        .opponents()
        .into_iter()
        .map(|p| before.life(p) - then.life(p))
        .max();
    paid >= 2
        && dealt.unwrap_or(0) < paid
        && then.life(seat) <= super::combat::crack_back(&then, &Vec::new()).max(LAST_LIFE)
}

/// The X below which a spell gives too little of what it can, and the lands from which nothing more is waited for.
const FAIR_X: u32 = 3;
const LATE: usize = 9;

/// What a spell with X in its cost gives up when `play` casts it for a small X that later turns would make larger.
fn small_x(seen: &Seen<'_>, window: Window, play: &PriorityAction) -> f64 {
    let PriorityAction::CastSpell(id) = play else {
        return 0.0;
    };
    let Some(times) = seen.card(*id).map(|card| u32::from(card.x_in_cost)) else {
        return 0.0;
    };
    let bodies = seen.bodies();
    let own = |body: &&super::seen::Body| body.controller == seen.seat() && body.is_land();
    if !follows(Rule::SmallX)
        || window != Window::Main
        || times == 0
        || bodies.iter().filter(own).count() >= LATE
    {
        return 0.0;
    }
    let left = threat::open_mana(seen, &bodies).saturating_sub(seen.mana_value(*id));
    SHORT_X * f64::from(FAIR_X.saturating_sub(left / times))
}

/// What each step of X below [`FAIR_X`] costs.
const SHORT_X: f64 = 3.0;

/// Whether `play` is an ability that costs mana, so that the mana bounds how often it is used.
pub(super) fn spends_mana(state: &GameState, play: &PriorityAction) -> bool {
    let PriorityAction::Activate(ability) = play else {
        return false;
    };
    follows(Rule::Sinks)
        && mtg_engine::ability_reader::ability(state, *ability)
            .is_some_and(|rule| rules::mana(&rule) > 0)
}

/// Whether `play` gains nothing by waiting past this window: a permanent, or a search for a land.
pub(super) fn its_moment(seen: &Seen<'_>, window: Window, play: &PriorityAction) -> bool {
    last_chance(seen, window, play) || searches::now(seen, window, play)
}

/// What a card in the hand is worth to the evaluation, and a little for what it reads in a permanent wrongly.
const CARD: f64 = 2.5;

/// Whether `play` casts a permanent that has no reason to wait with mana nothing else uses: the seat's second main
/// phase, and no answer in hand that needs the mana ([`hold_cost`]).
pub(super) fn last_chance(seen: &Seen<'_>, window: Window, play: &PriorityAction) -> bool {
    let PriorityAction::CastSpell(id) = play else {
        return false;
    };
    follows(Rule::Unspent)
        && window == Window::Main
        && seen.turn().step() == Step::Main2
        && hold_cost(&Settings::NORMAL, seen, window, play) <= 0.0
        && small_x(seen, window, play) <= 0.0
        && seen.card(*id).is_some_and(|card| {
            let read = threat::traits(card);
            read.permanent && !read.fast && !read.wipe
        })
        && !super::needs::waits(seen, *id)
}

/// Whether the permanent `play` casts leaves the seat as many untapped mana sources in `after` as it had: a Sol Ring.
fn pays_for_itself(
    engine: &Engine,
    after: &Engine,
    seat: mtg_core::ids::PlayerId,
    play: &PriorityAction,
) -> bool {
    let open = |engine: &Engine| {
        let seen = Seen::new(engine.state(), seat);
        threat::open_mana(&seen, &seen.bodies())
    };
    let source = matches!(play, PriorityAction::CastSpell(id)
        if Seen::new(engine.state(), seat).card(*id).is_some_and(makes_mana));
    source && open(after) >= open(engine)
}

/// Whether `card` is a permanent with a mana ability.
fn makes_mana(card: &mtg_cards::CardDefinition) -> bool {
    threat::traits(card).permanent
        && (!card.abilities.is_empty() || card.rules.iter().any(|rule| rule.is_mana_ability()))
}

/// How often a play that won with luck involved is compared with the pass again.
const SECOND_ROLLS: u64 = 2;

/// The play [`judge_plays`] found, and whether it judged every play.
struct Judged {
    /// The play, a pass when none beats passing.
    play: PriorityAction,
    /// The budget ran out before every play (or the pass) was simulated.
    cut: bool,
}

impl Judged {
    /// `play`, with whether the budget was `cut` short.
    fn new(play: PriorityAction, cut: bool) -> Self {
        Self { play, cut }
    }
}

/// The play among `plays` whose outcome at `horizon` beats passing by the knob `margin` (and, outside combat, changes
/// something that lasts beyond the turn), else a pass; `follow_ups` also weighs each of the best followed by a second
/// play ([`best_sequence`]).
fn judge_plays(
    search: &mut Search,
    engine: &Engine,
    seen: &Seen<'_>,
    window: Window,
    plays: &[PriorityAction],
    horizon: Horizon,
    follow_ups: bool,
) -> Judged {
    // A pass that would settle an empty stack leaves the table as it stands; played on, the last seat's would be scored
    // in the next step or turn, after other untaps and attacks than the plays beside it.
    let stands = horizon == Horizon::Settle
        && engine.state().stack().is_empty()
        && follows(Rule::PassStands);
    search.roll(0);
    let Some((baseline, left)) = passed(search, engine, horizon, stands) else {
        return Judged::new(PriorityAction::Pass, true);
    };
    let mut against = Against {
        seen,
        window,
        horizon,
        stands,
        baseline,
        // What the fight or a spell on the stack costs the seat anyway is no price of a play.
        stood: follows(Rule::FightLife).then_some(left),
        pass_through: None,
        complete: true,
    };
    let knobs = super::knobs::knobs();
    let mut best: Option<(f64, PriorityAction)> = None;
    // What the best play is worth beyond its outcome; none when it was judged by the end of the turn.
    let mut beyond: Option<f64> = None;
    let mut scored: Vec<(f64, PriorityAction, Box<Engine>)> = Vec::new();
    let mut gains: Vec<aside::Gain> = Vec::new();
    // The tables with other libraries and what the pass leads to in each, dealt once a play draws.
    let mut worlds: Vec<(Box<Engine>, f64)> = Vec::new();
    for play in plays {
        if !search.can_simulate() {
            against.complete = false;
            break;
        }
        let Some(led) = led_to(search, engine, play, &mut against) else {
            continue;
        };
        let Led {
            score,
            mut after,
            way,
            ..
        } = led;
        let better = best.as_ref().is_none_or(|(held, _)| score > *held);
        if way == Way::Mana {
            if better && score > baseline.score + knobs.margin + RITUAL {
                best = Some((score, play.clone()));
                beyond = None;
            }
            continue;
        }
        // A source that gives back the mana it took costs nothing: whatever comes next has at least as much.
        if window == Window::Main
            && follows(Rule::SpareMana)
            && score > baseline.score + knobs.margin
            && pays_for_itself(engine, &after, search.seat(), play)
        {
            return Judged::new(play.clone(), false);
        }
        // A permanent the evaluation reads little in (a tax, a clock) still beats a hand it never leaves.
        let score = if last_chance(seen, window, play) && led.outcome + CARD > baseline.score {
            score.max(baseline.score + knobs.margin + 0.01)
        } else {
            score
        };
        let drew = horizon == Horizon::NextTurn
            && follows(Rule::Redealt)
            && took_cards(engine, &after, search.seat());
        // Only what would be played is worth a second look.
        let score = if drew && (better || follow_ups) && score > baseline.score + knobs.margin {
            let gain = score - baseline.score;
            baseline.score
                + over_libraries(
                    search,
                    engine,
                    play,
                    horizon,
                    &mut worlds,
                    gain,
                    score - led.outcome,
                )
        } else {
            score
        };
        let level = horizon == Horizon::Settle && brings_as_much(seen, &after, play);
        // What follows a lucky draw is luck too: no second play is looked for behind it.
        if follow_ups && !drew {
            // The plays that may follow are read off the game it leads to.
            after.read_all();
            scored.push((score, play.clone(), after));
        }
        let ties = level || spare(seen, window, play) && score >= baseline.score;
        let wins = ties || score > baseline.score + knobs.margin;
        if !wins {
            let gain = led.outcome - baseline.score - knobs.margin;
            tried::refuse(play, "costs what is held for it", gain);
        }
        let gain = gain_of(seen, play, score - baseline.score, wins);
        gains.extend(gain.filter(|_| way == Way::Table));
        if wins && best.as_ref().is_none_or(|(held, _)| score > *held) {
            best = Some((score, play.clone()));
            beyond = (way == Way::Table && !level).then_some(score - led.outcome);
        }
    }
    let complete = against.complete;
    let weighed = Weighed {
        best,
        beyond,
        scored,
        gains,
        complete,
    };
    let how = (window, horizon, follow_ups);
    settled(search, engine, seen, how, baseline, stands, weighed)
}

/// The libraries dealt anew for a play that draws ([`over_libraries`]).
const LIBRARIES: u64 = 3;

/// The substream of their deals.
const DEALS: u64 = 0x0157_DEA1;

/// Whether `seat` has fewer cards in its library in `after`.
fn took_cards(engine: &Engine, after: &Engine, seat: mtg_core::ids::PlayerId) -> bool {
    let left = |engine: &Engine| engine.state().zone(Zone::Library(seat)).len();
    left(after) < left(engine)
}

/// What `play` gains over the pass on average over the library as it was dealt, where it gains `gain`, and
/// [`LIBRARIES`] more in `worlds`; `beyond` is what it is worth beside its outcome.
fn over_libraries(
    search: &mut Search,
    engine: &Engine,
    play: &PriorityAction,
    horizon: Horizon,
    worlds: &mut Vec<(Box<Engine>, f64)>,
    gain: f64,
    beyond: f64,
) -> f64 {
    if worlds.is_empty() {
        for deal in 0..LIBRARIES {
            let mut world = Box::new(engine.clone());
            let turn = u64::from(engine.state().turn().number());
            world.redeal(search.seat(), DEALS ^ deal ^ (turn << 8));
            let pass = Answer::Priority(PriorityAction::Pass);
            if let Some(passed) = search.outcome(&world, pass, horizon) {
                worlds.push((world, passed.score));
            }
        }
    }
    let (mut all, mut met) = (gain, 1.0);
    for (world, passed) in worlds.iter() {
        if let Some(played) = search.outcome(world, Answer::Priority(play.clone()), horizon) {
            all += played.score + beyond - passed;
            met += 1.0;
        }
    }
    all / met
}

/// What the plays of one question are judged against, and what they share.
struct Against<'a> {
    seen: &'a Seen<'a>,
    window: Window,
    horizon: Horizon,
    /// Whether a pass leaves the table as it is.
    stands: bool,
    /// What the pass leads to.
    baseline: super::sim::Outcome,
    /// The life the seat has after it.
    stood: Option<i32>,
    /// The pass played through the combat, once a play needs it ([`new_attacker`]).
    pass_through: Option<super::sim::Outcome>,
    /// Whether the budget lasted for every play.
    complete: bool,
}

/// What a play is worth by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// The table it leaves.
    Table,
    /// The attack it makes this turn.
    Attack,
    /// The spell its mana pays for.
    Mana,
}

/// What a play leads to.
struct Led {
    /// What it is worth, with what the evaluation does not see.
    score: f64,
    /// What the evaluation makes of it.
    outcome: f64,
    after: Box<Engine>,
    way: Way,
}

/// What `play` leads to; none when it cannot be made or a rule puts it aside.
fn led_to(
    search: &mut Search,
    engine: &Engine,
    play: &PriorityAction,
    against: &mut Against<'_>,
) -> Option<Led> {
    let (seen, window, baseline) = (against.seen, against.window, against.baseline);
    let (mut outcome, mut after) =
        search.played(engine, Answer::Priority(play.clone()), against.horizon)?;
    let gain = outcome.score - baseline.score;
    if pays_short_life(engine, &after, search.seat(), against.stood) {
        tried::refuse(play, "pays the last life", gain);
        return None;
    }
    let beside = beside(&search.settings(), seen, window, play);
    // What a spell makes mana for is judged in its place: the mana itself shows in no table.
    if window == Window::Main
        && let Some(paid) = paid_for(search, engine, play, &mut after)
    {
        return Some(Led {
            score: paid.score + beside,
            outcome: paid.score,
            after,
            way: Way::Mana,
        });
    }
    let mut exiled = from_exile(window, engine, &after, search.seat());
    let used = permitted(search, engine, window, &mut after)
        .filter(|used| used.score > outcome.score + exiled);
    let permits = used.is_some();
    if let Some(used) = used {
        (outcome, exiled) = (used, 0.0);
    }
    let same = against.stands && follows(Rule::SameTable);
    let unchanged = outcome.lasting == baseline.lasting
        || !permits && same && alike(engine, &after, search.seat());
    let told = exiled + untold::worth(seen, window, play);
    // A crew, an animation or a sorcery that strengthens the team lasts only the turn, but the attack it makes deals
    // damage that lasts: such a play is judged by the end of the turn, against the pass played as far.
    let fleeting = window != Window::Combat && unchanged && told <= 0.0;
    let before_combat = window == Window::Main && seen.turn().step() == Step::Main1;
    let attacks_only = fleeting
        && (before_combat && new_attacker(engine, &after, search.seat()) || strikes(seen, play));
    if fleeting && !attacks_only && !guards(&after, seen) {
        tried::refuse(play, "changes nothing that lasts", gain);
        return None;
    }
    // An Equipment on a creature shows little until the creature has attacked with it.
    if attacks_only || before_combat && moves_equipment(seen, play) {
        let shared = (&mut against.pass_through, &mut against.complete);
        match attacks_gain(search, engine, play, shared.0, shared.1) {
            Some(gain) if attacks_only => outcome.score = baseline.score + gain,
            Some(gain) => outcome.score = outcome.score.max(baseline.score + gain),
            None if attacks_only => {
                tried::refuse(play, "gains nothing by the attack", gain);
                return None;
            }
            None => {}
        }
    }
    let gained = count(outcome.sources.saturating_sub(baseline.sources));
    let ramp = ramp_worth(seen, window, baseline.sources, gained);
    Some(Led {
        score: outcome.score + told + ramp + beside,
        outcome: outcome.score,
        after,
        way: if attacks_only {
            Way::Attack
        } else {
            Way::Table
        },
    })
}

/// What passing leads to at the `horizon`, or the table as it `stands`, with the life the seat has there.
fn passed(
    search: &mut Search,
    engine: &Engine,
    horizon: Horizon,
    stands: bool,
) -> Option<(super::sim::Outcome, i32)> {
    let seat = search.seat();
    let life = |engine: &Engine| Seen::new(engine.state(), seat).life(seat);
    if stands {
        return Some((search.stands(engine), life(engine)));
    }
    let pass = Answer::Priority(PriorityAction::Pass);
    let (outcome, after) = search.played(engine, pass, horizon)?;
    Some((outcome, life(&after)))
}

/// Whether the seat has a creature untapped in `after` that is tapped now, after its attack: it blocks in the
/// opponents' turns.
fn guards(after: &Engine, seen: &Seen<'_>) -> bool {
    if !follows(Rule::Wakes) || seen.turn().step() != Step::Main2 {
        return false;
    }
    let then = Seen::new(after.state(), seen.seat());
    let own = seen.bodies().into_iter().filter(|body| {
        body.controller == seen.seat() && body.is_creature() && body.tapped && !body.cant_block
    });
    own.into_iter()
        .any(|body| then.body(body.id).is_some_and(|now| !now.tapped))
}

/// What [`judge_plays`] found.
struct Weighed {
    /// The best play that wins, with its score.
    best: Option<(f64, PriorityAction)>,
    /// What it is worth beyond its outcome; none when it was judged by the end of the turn.
    beyond: Option<f64>,
    /// The plays judged, for those that may follow them.
    scored: Vec<(f64, PriorityAction, Box<Engine>)>,
    /// The spells that gain something.
    gains: Vec<aside::Gain>,
    /// Whether the budget lasted for every play.
    complete: bool,
}

/// The play made of what was found in the `window` at the `horizon`: the best one if it wins over more rolls too, what
/// goes before it, or, with `follow_ups`, the first of the best two.
fn settled(
    search: &mut Search,
    engine: &Engine,
    seen: &Seen<'_>,
    (window, horizon, follow_ups): (Window, Horizon, bool),
    baseline: super::sim::Outcome,
    stands: bool,
    weighed: Weighed,
) -> Judged {
    let Weighed {
        mut best,
        beyond,
        scored,
        gains,
        complete,
    } = weighed;
    // A play that won with the dice in the game has to win over more rolls than one.
    if !follow_ups
        && follows(Rule::SameLuck)
        && search.roll(0)
        && let (Some((score, play)), Some(beyond)) = (&best, beyond)
    {
        let stood = stands.then_some(baseline);
        let first = score - baseline.score;
        let gain = first_and_more_rolls(search, engine, play, horizon, stood, (first, beyond));
        if gain < needed(seen, window, play) {
            tried::refuse(play, "gains nothing with other dice", first);
            best = None;
        }
    }
    if window == Window::Main
        && horizon == Horizon::Settle
        && let Some((_, PriorityAction::CastSpell(id))) = &best
        && let Some(first) = cast_before(search, engine, seen, &gains, *id, !follow_ups)
    {
        return Judged::new(PriorityAction::CastSpell(first), !complete);
    }
    if follow_ups {
        best = best_sequence(
            search,
            scored,
            baseline.score + super::knobs::knobs().margin,
        )
        .or(best);
    }
    let play = best.map_or(PriorityAction::Pass, |(_, play)| play);
    Judged::new(play, !complete)
}

/// Whether `play` moves an Equipment, judged by the attack it makes too: its other abilities, as the cards a planeswalker
/// that is an Equipment draws, are worth what they leave.
fn moves_equipment(seen: &Seen<'_>, play: &PriorityAction) -> bool {
    let PriorityAction::Activate(ability) = play else {
        return false;
    };
    let attaches = |effect: &Effect| matches!(effect, Effect::Attach { .. });
    follows(Rule::Equips)
        && equipment(seen.state(), ability.object).is_some()
        // The equip ability is a keyword's, which is not printed as a rule of its own.
        && rules::printed(seen, *ability).is_none_or(|rule| rules::any(rule.effects(), &attaches))
}

/// The spell `play` that gains `worth`, when it `wins` or finds cards: those are worth a little less than they cost here
/// and are cast at the end of the turn all the same.
fn gain_of(seen: &Seen<'_>, play: &PriorityAction, worth: f64, wins: bool) -> Option<aside::Gain> {
    let PriorityAction::CastSpell(id) = play else {
        return None;
    };
    let finds = || {
        seen.card(*id)
            .is_some_and(|card| threat::traits(card).finds)
    };
    (wins || worth > 0.0 && follows(Rule::Finders) && finds()).then(|| aside::Gain {
        id: *id,
        cost: seen.mana_value(*id),
        worth,
        permanent: aside::stands_alone(seen, *id),
    })
}

/// The spell to cast in place of `best`: the first of a better set, else, with `ordered`, one that goes before it.
fn cast_before(
    search: &mut Search,
    engine: &Engine,
    seen: &Seen<'_>,
    gains: &[aside::Gain],
    best: ObjectId,
    ordered: bool,
) -> Option<ObjectId> {
    let set = follows(Rule::Pairs)
        .then(|| first_of_set(search, engine, seen, gains, best))
        .flatten();
    set.or_else(|| {
        ordered
            .then(|| first_in_order(search, engine, seen, gains, best))
            .flatten()
    })
}

/// The first spell of the set that uses the mana better than `best` and what fits beside it ([`aside::better_set`]), as far
/// as the rest of the set can still be cast after it.
fn first_of_set(
    search: &mut Search,
    engine: &Engine,
    seen: &Seen<'_>,
    gains: &[aside::Gain],
    best: ObjectId,
) -> Option<ObjectId> {
    let open = open_and_pool(seen);
    let set = aside::better_set(gains, best, open)?;
    let (first, rest) = set.split_first()?;
    if rest.is_empty() {
        return None;
    }
    let cast = Answer::Priority(PriorityAction::CastSpell(first.id));
    let (_, mut after) = search.played(engine, cast, Horizon::Settle)?;
    after.read_all();
    let next = after.decision().filter(|next| next.player == seen.seat())?;
    let DecisionKind::Priority(options) = &next.kind else {
        return None;
    };
    rest.iter()
        .all(|gain| options.castable.contains(&gain.id))
        .then_some(first.id)
}

/// Spells tried in both orders with the best one.
const ORDERS: usize = 3;

/// How much better a table one order of two spells has to leave than the other.
const ORDERED: f64 = 0.5;

/// The spell of `gains` that is cast before `best` though the mana pays for both: one that finds cards while a land may
/// still be played and none is in hand, else one after which `best` leaves a better table than before it (what triggers
/// on the other, or makes it cheaper).
fn first_in_order(
    search: &mut Search,
    engine: &Engine,
    seen: &Seen<'_>,
    gains: &[aside::Gain],
    best: ObjectId,
) -> Option<ObjectId> {
    let open = open_and_pool(seen);
    let cost = gains.iter().find(|gain| gain.id == best)?.cost;
    let beside = |gain: &&aside::Gain| gain.id != best && gain.cost + cost <= open;
    let finds = |id: ObjectId| seen.card(id).is_some_and(|card| threat::traits(card).finds);
    if follows(Rule::Finders) && !finds(best) && wants_a_land(seen) {
        let finders = gains.iter().filter(beside).filter(|gain| finds(gain.id));
        if let Some(first) = finders.min_by_key(|gain| (gain.cost, gain.id)) {
            return Some(first.id);
        }
    }
    if !follows(Rule::Order) {
        return None;
    }
    let mut others: Vec<aside::Gain> = gains
        .iter()
        .filter(beside)
        .filter(|gain| gain.permanent)
        .copied()
        .collect();
    others.sort_by(|a, b| b.worth.total_cmp(&a.worth));
    let casting = |id| Answer::Priority(PriorityAction::CastSpell(id));
    let mut both = |first, second| {
        let (_, mut after) = search.played(engine, casting(first), Horizon::Settle)?;
        after.read_all();
        let next = after.decision().filter(|next| next.player == seen.seat())?;
        let DecisionKind::Priority(options) = &next.kind else {
            return None;
        };
        if !options.castable.contains(&second) {
            return None;
        }
        search
            .outcome(&after, casting(second), Horizon::Settle)
            .map(|outcome| outcome.score)
    };
    let mut first = None;
    for other in others.iter().take(ORDERS) {
        if let (Some(kept), Some(turned)) = (both(best, other.id), both(other.id, best))
            && turned > kept + ORDERED
            && first.is_none_or(|(held, _)| turned - kept > held)
        {
            first = Some((turned - kept, other.id));
        }
    }
    first.map(|(_, id)| id)
}

/// Whether the seat may still play a land this turn and holds none.
fn wants_a_land(seen: &Seen<'_>) -> bool {
    let played = seen.turn().lands_played() > 0;
    let land = |id: &ObjectId| {
        seen.card(*id)
            .is_some_and(|card| card.types.contains(&mtg_core::card::CardType::Land))
    };
    !played && !seen.own_hand().iter().any(land)
}

/// The mana the seat can still make and what floats.
fn open_and_pool(seen: &Seen<'_>) -> u32 {
    let player = seen.state().player(seen.seat());
    threat::open_mana(seen, &seen.bodies()) + player.map_or(0, |player| player.mana().total())
}

/// What `play` is worth beside its outcome: what the simulation cannot see of holding back, aiming and X.
fn beside(settings: &Settings, seen: &Seen<'_>, window: Window, play: &PriorityAction) -> f64 {
    cashed_in(seen, window, play) + searches::colors(seen, window, play)
        - hold_cost(settings, seen, window, play)
        - aim::misaim_cost(seen, play)
        - small_x(seen, window, play)
        - combo::plan::early(seen, window, play)
        + combo::plan::denies(seen, play)
}

/// What `gained` mana sources are worth beyond their outcome to a seat with `sources` of them.
fn ramp_worth(seen: &Seen<'_>, window: Window, sources: usize, gained: f64) -> f64 {
    let knobs = super::knobs::knobs();
    if window != Window::Main {
        0.0
    } else if count(sources) < knobs.ramp_until {
        knobs.ramp * gained
    } else if follows(Rule::SpareMana) && sources < dearest_card(seen, None) {
        0.5 * knobs.ramp * gained
    } else {
        0.0
    }
}

/// How far `play` has to beat the pass. At an opponent's end step an ability spends mana and untapped permanents that
/// untap before they could be used again, so one that loses nothing is worth its card selection ([`spare`]).
fn needed(seen: &Seen<'_>, window: Window, play: &PriorityAction) -> f64 {
    if spare(seen, window, play) {
        0.0
    } else {
        super::knobs::knobs().margin
    }
}

/// What `play` gains over the pass on average over its first roll of the dice and [`SECOND_ROLLS`] more: `first` is
/// that first gain with what the play is worth beyond its outcome, `stood` the pass when no simulation has to find it.
fn first_and_more_rolls(
    search: &mut Search,
    engine: &Engine,
    play: &PriorityAction,
    horizon: Horizon,
    stood: Option<super::sim::Outcome>,
    first: (f64, f64),
) -> f64 {
    let (mut gain, beyond) = first;
    let mut rolls = 1.0;
    for roll in 1..=SECOND_ROLLS {
        search.roll(roll);
        let passed = stood
            .or_else(|| search.outcome(engine, Answer::Priority(PriorityAction::Pass), horizon));
        let played = search.outcome(engine, Answer::Priority(play.clone()), horizon);
        if let (Some(passed), Some(played)) = (passed, played) {
            gain += played.score + beyond - passed.score;
            rolls += 1.0;
        }
    }
    search.roll(0);
    gain / rolls
}

/// Whether `play` casts a sorcery, or before combat an instant that takes a blocker out of the way, while the seat has a
/// creature to attack with, or uses an ability before combat that
/// takes a blocker out of the way, or one that adds a combat: when nothing of it lasts, what it does (a stronger team, another combat, blockers
/// held off) is for this turn's attack.
fn strikes(seen: &Seen<'_>, play: &PriorityAction) -> bool {
    if let PriorityAction::Activate(ability) = play {
        let Some(rule) = rules::printed(seen, *ability) else {
            return false;
        };
        let opens = follows(Rule::Openers)
            && seen.turn().step() == Step::Main1
            && rules::any(rule.effects(), &rules::clears_the_way);
        let again = |effect: &Effect| matches!(effect, Effect::AddPhase { .. });
        return opens || follows(Rule::Again) && rules::any(rule.effects(), &again);
    }
    let PriorityAction::CastSpell(id) = play else {
        return false;
    };
    let opens = follows(Rule::Parted) && seen.turn().step() == Step::Main1;
    let lasts_for_the_attack = |card: &mtg_cards::CardDefinition| {
        card.types.contains(&mtg_core::card::CardType::Sorcery)
            || opens
                && card.types.contains(&mtg_core::card::CardType::Instant)
                && rules::card_does(card, &rules::clears_the_way)
    };
    follows(Rule::Strikes)
        && seen.card(*id).is_some_and(lasts_for_the_attack)
        && seen
            .bodies()
            .iter()
            .any(|body| body.controller == seen.seat() && body.is_creature() && !body.cant_attack)
}

/// What a play that lasts no longer than the turn is worth by the end of it, against `through`, the pass played as far
/// (found once, when first asked for): its gain, or `None` when it changes nothing by then either. `complete` turns
/// false when the budget ends first.
fn attacks_gain(
    search: &mut Search,
    engine: &Engine,
    play: &PriorityAction,
    through: &mut Option<super::sim::Outcome>,
    complete: &mut bool,
) -> Option<f64> {
    if through.is_none() {
        *through = search.outcome(
            engine,
            Answer::Priority(PriorityAction::Pass),
            Horizon::EndOfTurn,
        );
    }
    let passed = *through;
    let attacked = passed
        .and_then(|_| search.outcome(engine, Answer::Priority(play.clone()), Horizon::EndOfTurn));
    let (Some(passed), Some(attacked)) = (passed, attacked) else {
        *complete &= search.can_simulate();
        return None;
    };
    (attacked.lasting != passed.lasting).then_some(attacked.score - passed.score)
}

/// The knob `ramp` per mana source `play` adds in the main phase while the seat has fewer than the knob `ramp_until`
/// (simulated until the stack settles): what the policy knows about developing mana first, for the tree search's root
/// answers. 0 outside the main phase or when nothing can be simulated.
pub fn ramp_bonus(
    search: &mut Search,
    engine: &Engine,
    window: Window,
    play: &PriorityAction,
) -> f64 {
    let knobs = super::knobs::knobs();
    if window != Window::Main || !matches!(play, PriorityAction::CastSpell(_)) {
        return 0.0;
    }
    let pass = Answer::Priority(PriorityAction::Pass);
    let Some(before) = search.outcome(engine, pass, Horizon::Settle) else {
        return 0.0;
    };
    if count(before.sources) >= knobs.ramp_until {
        return 0.0;
    }
    search
        .outcome(engine, Answer::Priority(play.clone()), Horizon::Settle)
        .map_or(0.0, |after| {
            knobs.ramp * count(after.sources.saturating_sub(before.sources))
        })
}

/// The share of held interaction's worth that tapping below it loses: a counterspell only works in reply, so all of
/// it; removal and tricks can still be cast on the seat's own turn, so a quarter.
fn reactive(share: f64) -> f64 {
    let knobs = super::knobs::knobs();
    if (share - knobs.counter).abs() < f64::EPSILON {
        share
    } else {
        share * knobs.reactive
    }
}

/// The cards in hand from which the seat spends its mana rather than keep it up: past the maximum hand size it would
/// discard.
const CROWDED_HAND: usize = 8;

/// The share of an answer's worth that a play at sorcery speed which takes its mana has to beat.
const DOUBT: f64 = 0.5;

/// What `play` must gain beyond the margin in `window` when the seat plays carefully: a main-phase play that leaves
/// too little mana for the instant-speed interaction the seat holds pays for that interaction's worth
/// ([`threat::hold_value`]) by its share of the opponents, a mana source nothing; a flash permanent or other instant in the main phase waits for the opponents' turn.
/// Interaction cast at any time already pays its worth in the evaluation ([`threat::held_interaction`]).
pub fn hold_cost(
    settings: &Settings,
    seen: &Seen<'_>,
    window: Window,
    play: &PriorityAction,
) -> f64 {
    if !settings.careful || window != Window::Main {
        return 0.0;
    }
    let PriorityAction::CastSpell(id) = play else {
        return 0.0;
    };
    let Some(card) = seen.card(*id) else {
        return 0.0;
    };
    let traits = threat::traits(card);
    let opponents = !seen.opponents().is_empty();
    let mut cost = 0.0;
    if opponents && traits.fast {
        cost += if traits.permanent {
            super::knobs::knobs().flash_wait
        } else {
            super::knobs::knobs().instant_wait
        };
    }
    let bodies = seen.bodies();
    let open = threat::open_mana(seen, &bodies);
    let after = open.saturating_sub(seen.mana_value(*id));
    let held = threat::fast_interaction(seen, Some(*id));
    let lost: f64 = held
        .iter()
        .filter(|(cost, _)| *cost <= open && *cost > after)
        .map(|(_, share)| reactive(*share))
        .fold(0.0, f64::max);
    cost += reserve(seen, *id, &bodies, open, after);
    // A hand that would go past its maximum size at the end of the turn spends rather than discards.
    let crowded = seen.own_hand().len() >= CROWDED_HAND;
    // One answer meets one of the opponents' spells: the more of them there are, the less it is worth not to play.
    let develops = follows(Rule::Develop);
    let share = if develops {
        1.0 / count(seen.opponents().len().max(1))
    } else {
        1.0
    };
    if lost > 0.0 && opponents && !crowded && !(develops && makes_mana(card)) {
        // Without a look at the opponents' turn: an answer often finds nothing to meet, a creature on the table works every turn; one with flash loses nothing by
        // waiting.
        let doubt = if follows(Rule::Tempo) && !settings.lookahead && !traits.fast {
            DOUBT
        } else {
            1.0
        };
        let worth = threat::hold_value(seen).min(stakes(seen, &bodies));
        cost += super::knobs::knobs().tap_out * doubt * lost * share * worth;
    }
    cost
}

/// What the dearest spell an opponent can pay for on their next turn is worth to stop ([`Rule::Stakes`]), by their mana
/// sources and the land they may play.
fn stakes(seen: &Seen<'_>, bodies: &[Body]) -> f64 {
    if !follows(Rule::Stakes) {
        return f64::INFINITY;
    }
    let most = (seen.opponents().into_iter())
        .map(|player| {
            let own = |body: &&Body| body.controller == player && body.source;
            bodies.iter().filter(own).count() + 1
        })
        .max();
    count(most.unwrap_or(0))
}

/// What the spell `spell` costs because the mana it leaves no longer pays for the instant in hand that meets the combo an
/// opponent is near ([`Rule::Reserve`]).
fn reserve(seen: &Seen<'_>, spell: ObjectId, bodies: &[Body], open: u32, after: u32) -> f64 {
    if !follows(Rule::Reserve) {
        return 0.0;
    }
    let (mut taken, mut left): (f64, f64) = (0.0, 0.0);
    for id in seen.own_hand().iter().filter(|id| **id != spell) {
        let cost = seen.mana_value(*id);
        let answers = |card| combo::decks::read(card).answer;
        if cost > open || !seen.card(*id).is_some_and(answers) {
            continue;
        }
        let meets = combo::stops::meets(seen, *id, bodies);
        // One that can still be paid for answers as well.
        if cost > after {
            taken = taken.max(meets);
        } else {
            left = left.max(meets);
        }
    }
    super::knobs::knobs().reserve * (taken - left).max(0.0)
}

/// How many of the best plays a lookahead tries a second play after.
const SEQUENCES: usize = 3;

/// The first play of the best two-play sequence among the [`SEQUENCES`] best of `scored` (each with its score and the
/// game after it): each is worth the best of itself and itself followed by any play the seat can make next, so mana is
/// spent on the pair that uses it best. `None` when no sequence beats `bar`.
fn best_sequence(
    search: &mut Search,
    mut scored: Vec<(f64, PriorityAction, Box<Engine>)>,
    bar: f64,
) -> Option<(f64, PriorityAction)> {
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut best: Option<(f64, PriorityAction)> = None;
    for (score, play, after) in scored.into_iter().take(SEQUENCES) {
        let mut worth = score;
        if let Some(DecisionKind::Priority(next)) = after.decision().map(|d| &d.kind)
            && after.decision().is_some_and(|d| d.player == search.seat())
        {
            let seen = Seen::new(after.state(), search.seat());
            for second in plays(&seen, next) {
                if !search.can_simulate() {
                    break;
                }
                let cost = aim::misaim_cost(&seen, &second);
                if let Some(outcome) =
                    search.outcome(&after, Answer::Priority(second), Horizon::Settle)
                {
                    worth = worth.max(outcome.score - cost);
                }
            }
        }
        if worth > bar && best.as_ref().is_none_or(|(held, _)| worth > *held) {
            best = Some((worth, play));
        }
    }
    best
}

/// A small count as a float.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}
