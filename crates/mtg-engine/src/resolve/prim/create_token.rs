//! `Effect::CreateToken`: tokens enter the battlefield under a player's control (CR 111).

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::assemble::token_definition;
use mtg_cards::card::{TokenFile, TokenSpec};
use mtg_cards::definition::Layout;
use mtg_cards::effect::{Effect, TokenRef};
use mtg_cards::modify::Modification;
use mtg_cards::refs::Ref;
use mtg_cards::value::{Amount, CounterKind};
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};

use super::aims::Alike;
use super::wrong_effect;
use crate::attach::{self, Host};
use crate::caps::caps;
use crate::choose::{AimedTokens, ChoiceOption, Questions, Stop, Target};
use crate::combat::{AttackTarget, defenders_for};
use crate::copies::token_values;
use crate::counters::CountersChanged;
use crate::events::Event;
use crate::object::{GameObject, ObjectRef};
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::state::GameState;
use crate::tokens::TokenCreated;
use crate::wording;

/// What a predefined token is: the description in its file (`cards/tokens/<id>.json`).
fn predefined(id: &str) -> Result<&'static TokenFile, ResolveError> {
    mtg_cards::builtin::library()
        .ok()
        .and_then(|library| library.token(id))
        .ok_or_else(|| ResolveError::Invalid(format!("there is no predefined token `{id}`")))
}

/// The definition of a predefined token: a transforming token (the Incubator) has its back face as a second face.
pub(super) fn w7c_predefined_definition(id: &str) -> Result<CardDefinition, ResolveError> {
    let file = predefined(id)?;
    let front = token_definition(&file.token, &caps());
    Ok(match &file.back {
        Some(back) => front.clone().with_faces(
            Layout::Transform,
            vec![front, token_definition(back, &caps())],
        ),
        None => front,
    })
}

/// What a token is made from.
#[derive(Debug, Clone)]
pub(super) struct MadeFrom {
    /// Its characteristics and abilities.
    pub definition: Arc<CardDefinition>,
    /// The object it copies when it is a copy.
    pub copy_of: Option<ObjectRef>,
    /// Whether it enters with its back face up.
    pub back_up: bool,
}

impl MadeFrom {
    /// The token `object` made from this, which enters untapped under `controller`.
    pub(super) fn token(&self, object: ObjectId, controller: PlayerId) -> TokenCreated {
        let mut token = TokenCreated {
            object,
            copy_of: self.copy_of,
            controller,
            name: String::new(),
            tapped: false,
            attacking: None,
            blocking: None,
            back_up: self.back_up,
            definition: Arc::clone(&self.definition),
        };
        token.name = token.shown().name.clone();
        token
    }
}

impl From<CardDefinition> for MadeFrom {
    fn from(definition: CardDefinition) -> Self {
        Arc::new(definition).into()
    }
}

impl From<Arc<CardDefinition>> for MadeFrom {
    fn from(definition: Arc<CardDefinition>) -> Self {
        MadeFrom {
            definition,
            copy_of: None,
            back_up: false,
        }
    }
}

/// What a token that is a copy of `named` is: its copiable values (CR 707.2) with the exceptions of the copy effect
/// (CR 707.9b). An object that has left is read by last known information; one that cannot be copied (a transformed
/// permanent) makes no token, and neither does an instant or sorcery card, which is no permanent (CR 111.2).
pub(super) fn copy_of_object(
    cx: &Cx<'_>,
    named: ObjectRef,
    except: &[Modification],
    no_mana_cost: bool,
) -> Result<Option<MadeFrom>, ResolveError> {
    let Some((mut values, back_up)) = token_values(cx.state(), named, cx.scope.snapshot_of(named))
    else {
        return Ok(None);
    };
    for modification in except {
        // Base power and toughness set by amounts are worked out now ("half that creature's power, rounded up").
        let fixed;
        let modification = match modification {
            Modification::SetPT { power, toughness } => {
                let worked = |amount: &Amount| -> Result<Amount, ResolveError> {
                    Ok(Amount::Fixed(
                        i32::try_from(cx.scope.amount(amount)?).unwrap_or(i32::MAX),
                    ))
                };
                fixed = Modification::SetPT {
                    power: worked(power)?,
                    toughness: worked(toughness)?,
                };
                &fixed
            }
            other => other,
        };
        if !values.except(modification) {
            return Err(ResolveError::Unsupported("Effect.CreateToken.Copy.Except"));
        }
    }
    if rul6_no_permanent(&values.types) {
        return Ok(None);
    }
    if no_mana_cost {
        values.mana_cost = None;
        for face in values.faces_excepted() {
            face.mana_cost = None;
        }
    }
    Ok(Some(MadeFrom {
        definition: Arc::new(values),
        copy_of: Some(named),
        back_up,
    }))
}

/// Whether a token of these card types could not be on the battlefield: an instant or a sorcery and nothing else.
fn rul6_no_permanent(types: &BTreeSet<CardType>) -> bool {
    !types.is_empty()
        && types.iter().all(|kind| {
            matches!(
                kind,
                CardType::Instant | CardType::Sorcery | CardType::Kindred
            )
        })
}

/// The tokens that are copies of each object `of` names (CR 111.10), each object once.
fn copies_of(
    cx: &Cx<'_>,
    of: &Ref,
    except: &[Modification],
    no_mana_cost: bool,
) -> Result<Vec<MadeFrom>, ResolveError> {
    let mut found: Vec<MadeFrom> = Vec::new();
    for named in cx.scope.objects(of)? {
        if found.iter().any(|made| made.copy_of == Some(named)) {
            continue;
        }
        found.extend(copy_of_object(cx, named, except, no_mana_cost)?);
    }
    Ok(found)
}

/// What a player who puts tokens onto the battlefield attacking may have them attack: the other players and the
/// planeswalkers they control, while that player's own attack is under way and its attackers are declared.
pub(super) fn attackable(state: &GameState, player: PlayerId) -> Vec<(AttackTarget, ChoiceOption)> {
    if !state.is_active(player) || !state.combat().attackers_declared() {
        return Vec::new();
    }
    defenders_for(state, player)
        .into_iter()
        .map(|target| {
            let option = match target {
                AttackTarget::Player(seat) => ChoiceOption::Player(seat),
                AttackTarget::Planeswalker(walker) => ChoiceOption::Label(
                    state
                        .object(walker)
                        .map_or_else(String::new, |o| o.card().name.clone()),
                ),
            };
            (target, option)
        })
        .collect()
}

/// The players and planeswalkers a union names as what the tokens may attack ("that player or a planeswalker they
/// control"); a permanent that left and came back is no longer named (CR 400.7).
pub(super) fn r407_defenders(
    cx: &Cx<'_>,
    against: &Ref,
) -> Result<Vec<AttackTarget>, ResolveError> {
    let state = cx.state();
    Ok(cx
        .scope
        .refs(against)?
        .into_iter()
        .filter_map(|target| match target {
            Target::Player(seat) => Some(AttackTarget::Player(seat)),
            Target::Object(named)
                if state.object(named.id).map(GameObject::reference) == Some(named) =>
            {
                Some(AttackTarget::Planeswalker(named.id))
            }
            Target::Object(_) => None,
        })
        .collect())
}

/// What a player's tokens attack when the effect names it (CR 508.4a): the first player, planeswalker or battle
/// `against` names, while that player may still attack it; otherwise nothing.
fn named_defender(
    cx: &Cx<'_>,
    against: &Ref,
    player: PlayerId,
) -> Result<Option<AttackTarget>, ResolveError> {
    let state = cx.state();
    let aim = match cx.scope.refs(against)?.first() {
        Some(Target::Player(seat)) => AttackTarget::Player(*seat),
        // A permanent that left and came back is a new object and is no longer the one attacked (CR 400.7).
        Some(Target::Object(named))
            if state.object(named.id).map(GameObject::reference) == Some(*named) =>
        {
            AttackTarget::Planeswalker(named.id)
        }
        _ => return Ok(None),
    };
    Ok(attackable(state, player)
        .iter()
        .any(|(target, _)| *target == aim)
        .then_some(aim))
}

/// The attacking creature `player`'s token enters blocking: the one `blocking` names while it still attacks `player`
/// or a planeswalker of theirs, after blockers are declared; none otherwise, and the token just enters. When `blocking`
/// names several creatures, a token that is a copy of one of them blocks that one ("for each creature attacking you,
/// create a token that's a copy of that creature and that's blocking that creature"), and any other the first.
fn ep23_blocked(
    cx: &Cx<'_>,
    blocking: &Ref,
    player: PlayerId,
    copy_of: Option<ObjectRef>,
) -> Result<Option<ObjectId>, ResolveError> {
    let state = cx.state();
    let named: Vec<ObjectRef> = cx
        .scope
        .refs(blocking)?
        .into_iter()
        .filter_map(|target| match target {
            Target::Object(object) => Some(object),
            Target::Player(_) => None,
        })
        .collect();
    let Some(named) = copy_of
        .filter(|copied| named.contains(copied))
        .or_else(|| named.first().copied())
    else {
        return Ok(None);
    };
    if state.object(named.id).map(GameObject::reference) != Some(named)
        || !state.combat().blockers_declared().contains(&player)
    {
        return Ok(None);
    }
    Ok(state
        .combat()
        .attackers()
        .iter()
        .find(|attack| attack.object() == named.id && attack.defender(state) == Some(player))
        .map(crate::combat::Attacker::object))
}

/// The tokens an effect makes for a player, `number` from each of `made_from`, by what they are: those with the same
/// characteristics are alike, whatever each was copied from.
fn alike(made_from: &[MadeFrom], number: usize) -> Vec<Alike> {
    let mut kinds: Vec<(&MadeFrom, Vec<usize>)> = Vec::new();
    for (at, made) in made_from.iter().enumerate() {
        let places = at * number..(at + 1) * number;
        let same = kinds.iter_mut().find(|(kind, _)| {
            kind.back_up == made.back_up
                && (Arc::ptr_eq(&kind.definition, &made.definition)
                    || kind.definition == made.definition)
        });
        match same {
            Some((_, found)) => found.extend(places),
            None => kinds.push((made, places.collect())),
        }
    }
    kinds
        .into_iter()
        .map(|(made, places)| {
            let shown = if made.back_up {
                made.definition.face(1)
            } else {
                &made.definition
            };
            Alike {
                tokens: AimedTokens {
                    name: shown.name.clone(),
                    power: shown.power.unwrap_or(0),
                },
                places,
            }
        })
        .collect()
}

/// What each of the tokens of `player`, `number` from each of `made_from`, attacks when the effect names no one target:
/// their controller chooses how many of those alike attack whom, among `among` when the effect names several (CR 508.4).
fn chosen_defenders(
    cx: &Cx<'_>,
    questions: &mut Questions<'_>,
    player: PlayerId,
    (made_from, number): (&[MadeFrom], usize),
    among: Option<&[AttackTarget]>,
) -> Result<Vec<Option<AttackTarget>>, Stop> {
    let mut targets = attackable(cx.state(), player);
    if let Some(among) = among {
        targets.retain(|(target, _)| among.contains(target));
    }
    let count = made_from.len() * number;
    if targets.len() < 2 {
        return Ok(vec![targets.first().map(|(target, _)| *target); count]);
    }
    let kinds = alike(made_from, number);
    super::aims::shared(questions, cx.state(), player, &targets, &kinds, count)
}

/// What each token the effect makes is made from: a predefined or described token, a token sized by an amount counted
/// now (never below zero), the card of a name the game can conjure (none when it cannot), or the copies of the objects a
/// reference names.
pub(super) fn made_from(cx: &Cx<'_>, token: &TokenRef) -> Result<Vec<MadeFrom>, ResolveError> {
    Ok(match token {
        TokenRef::Named(id) => vec![w7c_predefined_definition(id)?.into()],
        TokenRef::Card(name) => cx
            .state()
            .conjurable
            .get(name)
            .map(|card| Arc::clone(card).into())
            .into_iter()
            .collect(),
        TokenRef::Custom(spec) => {
            let spec = super::cle_maker::cle_made_by(cx, spec);
            vec![token_definition(&spec, &caps()).into()]
        }
        TokenRef::Sized {
            size,
            toughness,
            token,
        } => {
            let stat = |amount: &Amount| -> Result<i32, ResolveError> {
                Ok(i32::try_from(cx.scope.amount(amount)?.max(0)).unwrap_or(i32::MAX))
            };
            let power = stat(size)?;
            let spec = TokenSpec {
                power: Some(power),
                toughness: Some(toughness.as_ref().map_or(Ok(power), stat)?),
                ..super::cle_maker::cle_made_by(cx, token).into_owned()
            };
            vec![token_definition(&spec, &caps()).into()]
        }
        TokenRef::CopyOf {
            of,
            except,
            no_mana_cost,
        } => copies_of(cx, of, except, *no_mana_cost)?,
        TokenRef::EntersWith { token, .. } => made_from(cx, token)?,
        TokenRef::P158WithTriggersOf { token, of } => {
            vec![super::p158_triggers_of::p158_with_triggers_of(cx, token, of)?.into()]
        }
        TokenRef::R4700OfChosen { size } => {
            let Some(spec) = r4700_of_chosen(cx, size)? else {
                return Ok(Vec::new());
            };
            vec![token_definition(&spec, &caps()).into()]
        }
    })
}

/// The counters each token enters with (`TokenRef::EntersWith`), counted before any token enters.
fn cle3_counters(cx: &Cx<'_>, token: &TokenRef) -> Result<Vec<(CounterKind, i32)>, ResolveError> {
    let mut found = Vec::new();
    let mut at = token;
    while let TokenRef::EntersWith {
        token,
        counter,
        count,
    } = at
    {
        let count = i32::try_from(cx.scope.amount(count)?.max(0)).unwrap_or(i32::MAX);
        if count > 0 {
            found.push((counter.clone(), count));
        }
        at = token;
    }
    Ok(found)
}

/// The creature token of the colour and creature type the source chose as it entered, of the size counted now; none
/// when it chose no colour and type.
fn r4700_of_chosen(cx: &Cx<'_>, size: &Amount) -> Result<Option<TokenSpec>, ResolveError> {
    let Some(crate::object::Chosen::ColorAndType(color, subtype)) = cx.scope.entered_choice()
    else {
        return Ok(None);
    };
    let size = i32::try_from(cx.scope.amount(size)?.max(0)).unwrap_or(i32::MAX);
    Ok(Some(TokenSpec {
        name: subtype.0.clone(),
        colors: vec![*color],
        supertypes: Vec::new(),
        types: vec![mtg_core::card::CardType::Creature],
        subtypes: vec![subtype.clone()],
        power: Some(size),
        toughness: Some(size),
        abilities: Vec::new(),
        mana_cost: None,
    }))
}

#[cfg(test)]
mod ep31_card_token;

/// Each player `who` names who is still in the game creates `count` tokens, which enter tapped when the effect says
/// so. A token that enters attacking (CR 508.4) was never declared as an attacker, so nothing triggers on its
/// attack; its controller chooses the player or planeswalker each attacks when there is more than one (an attack by
/// someone else's turn, or with no attackers declared yet, is no attack: the token just enters).
///
/// The characteristics and abilities come from the description, with the abilities the engine runs; they are in the
/// event, so a log folds with no card data at hand.
#[allow(clippy::too_many_lines)] // the token, its copies and where it enters
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::CreateToken {
        who,
        token,
        count,
        tapped,
        attacking,
        against,
        blocking,
        bind,
    } = effect
    else {
        return Err(wrong_effect("CreateToken"));
    };
    let made_from = made_from(cx, token)?;
    let counters = cle3_counters(cx, token)?;
    let state = cx.state();
    let number = usize::try_from(cx.scope.amount(count)?.max(0)).unwrap_or(0);
    let players: Vec<PlayerId> = cx
        .scope
        .players(who)?
        .into_iter()
        .filter(|player| state.is_alive(*player))
        .collect();
    if number == 0 || players.is_empty() {
        return Ok(none_made(bind.as_ref()));
    }
    let each = number.saturating_mul(made_from.len());
    crate::bound::tokens(state, each.saturating_mul(players.len()))?;
    let mut hosts = R6601Hosts::new(cx);
    let mut aims: Vec<(PlayerId, Vec<Option<AttackTarget>>)> = Vec::with_capacity(players.len());
    // "Tapped and attacking that player or a planeswalker they control": the controller chooses among them.
    let among = match against {
        Some(against @ Ref::Union(_)) if *attacking => Some(r407_defenders(cx, against)?),
        _ => None,
    };
    for player in players.iter().copied() {
        let aim = match against {
            _ if !*attacking => vec![None; each],
            Some(against) if among.is_none() => vec![named_defender(cx, against, player)?; each],
            _ => {
                let questions = &mut hosts.questions;
                let made = (made_from.as_slice(), number);
                match chosen_defenders(cx, questions, player, made, among.as_deref()) {
                    Ok(chosen) => chosen,
                    Err(stop) => return Stop::settle(Err(stop)),
                }
            }
        };
        aims.push((player, aim));
    }
    let first = state.next_object().get();
    let mut made = 0;
    let mut events = Vec::with_capacity(players.len() * number * made_from.len());
    for (controller, aims) in aims {
        let mut aims = aims.into_iter();
        for made_of in &made_from {
            let copy_of = made_of.copy_of;
            let blocked = match blocking {
                Some(blocking) if aims.as_slice().iter().all(Option::is_none) => {
                    ep23_blocked(cx, blocking, controller, copy_of)?
                }
                _ => None,
            };
            for aim in aims.by_ref().take(number) {
                let id = ObjectId(first + made);
                let mut token = made_of.token(id, controller);
                token.tapped = *tapped;
                token.attacking = aim;
                token.blocking = blocked;
                let walker = crate::r371_token_loyalty::entering(id, token.shown());
                let saga = crate::saga::r121_token_entering(id, token.shown());
                let created = Event::TokenCreated(token);
                // An Aura token enters attached to what its controller chooses, and one with nothing to enchant is
                // not created (CR 303.4f).
                let attached = match hosts.r6601_host(&created, controller) {
                    Ok(Some(attached)) => attached,
                    Ok(None) => continue,
                    Err(stop) => return Stop::settle(Err(stop)),
                };
                events.push(created);
                events.extend(attached);
                events.extend(walker);
                events.extend(saga);
                events.extend(counters.iter().map(|(counter, delta)| {
                    Event::CountersChanged(CountersChanged {
                        on: Target::Object(ObjectRef { id, counter: 0 }),
                        counter: counter.clone(),
                        delta: *delta,
                    })
                }));
                made += 1;
            }
        }
    }
    let bound = bound_tokens(bind.as_ref(), first, made);
    Ok(Run::Done {
        events,
        bound,
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// No token is made: the name a later effect reads is bound to no object, so what it does to "it" or "each of them" does
/// nothing.
fn none_made(bind: Option<&String>) -> Run {
    Run::Done {
        events: Vec::new(),
        bound: bound_tokens(bind, 0, 0),
        snapshots: Vec::new(),
        next: Next::Sibling,
    }
}

/// The name bound to the `made` tokens that took the object numbers from `first` on: a token is a new object, so its
/// zone-change counter starts at 0.
pub(super) fn bound_tokens(
    bind: Option<&String>,
    first: u64,
    made: u64,
) -> Vec<(String, Vec<Target>)> {
    bind.into_iter()
        .map(|name| {
            let named = (0..made).map(|n| {
                Target::Object(ObjectRef {
                    id: ObjectId(first + n),
                    counter: 0,
                })
            });
            (name.clone(), named.collect())
        })
        .collect()
}

/// The hosts of the Aura tokens a step creates: each is asked with the tokens before it already made, in a scratch copy
/// of the state.
struct R6601Hosts<'a> {
    questions: Questions<'a>,
    state: &'a GameState,
    /// The state with the tokens made so far, once an Aura token is made.
    scratch: Option<GameState>,
    /// The tokens made before the first Aura token, folded into the scratch state when it is made.
    before: Vec<Event>,
}

impl<'a> R6601Hosts<'a> {
    fn new(cx: &'a Cx<'_>) -> Self {
        R6601Hosts {
            questions: Questions::new(cx),
            state: cx.state(),
            scratch: None,
            before: Vec::new(),
        }
    }

    /// The attachment a created token enters with: none for a token that is no Aura, the event attaching an Aura to
    /// the permanent or player its controller chooses among those it may enchant (CR 303.4f), and `None` for an Aura
    /// with nothing to enchant, which is not created.
    fn r6601_host(
        &mut self,
        created: &Event,
        controller: PlayerId,
    ) -> Result<Option<Vec<Event>>, Stop> {
        let Event::TokenCreated(token) = created else {
            return Ok(Some(Vec::new()));
        };
        let is_aura = token
            .definition
            .types
            .contains(&mtg_core::card::CardType::Enchantment)
            && token
                .definition
                .subtypes
                .iter()
                .any(|subtype| subtype.0 == "Aura");
        if !is_aura && self.scratch.is_none() {
            self.before.push(created.clone());
            return Ok(Some(Vec::new()));
        }
        let fold = |scratch: &mut GameState, event: &Event| {
            crate::fold::apply_event(scratch, event).map_err(|error| {
                Stop::Fail(ResolveError::Invalid(format!(
                    "a token can't be made: {error:?}"
                )))
            })
        };
        if self.scratch.is_none() {
            let mut scratch = self.state.clone();
            for event in &self.before {
                fold(&mut scratch, event)?;
            }
            self.scratch = Some(scratch);
        }
        let Some(scratch) = self.scratch.as_mut() else {
            return Ok(None);
        };
        fold(scratch, created)?;
        if !is_aura {
            return Ok(Some(Vec::new()));
        }
        let Some(object) = scratch.object(token.object) else {
            return Ok(None);
        };
        let mut objects =
            attach::hosts_when_entering(scratch, object, controller).unwrap_or_default();
        // A permanent that enters with it is nothing it can enchant (CR 303.4f).
        objects.retain(|host| self.state.object(*host).is_some());
        let players = attach::player_hosts_when_entering(scratch, object, controller);
        let host = match (objects.as_slice(), players.as_slice()) {
            ([], []) => None,
            ([one], _) => Some(Host::Object(*one)),
            ([], [one]) => Some(Host::Player(*one)),
            ([], _) => {
                let options = players.iter().copied().map(ChoiceOption::Player).collect();
                let at = self
                    .questions
                    .w9b_option(controller, options, wording::ENCHANT.into())?;
                players.get(at).copied().map(Host::Player)
            }
            _ => self
                .questions
                .cards(controller, objects, (1, 1), wording::ENCHANT.into())?
                .first()
                .copied()
                .map(Host::Object),
        };
        let Some(host) = host else {
            return Ok(None);
        };
        let attach = host.attach(token.object);
        fold(scratch, &attach)?;
        Ok(Some(vec![attach]))
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a token maker creates the number asked for each player it names, under that player's control, with the characteristics and the abilities of the description it names (inline or predefined), tapped when it says so; a token enters attacking only on its controller's own attack after attackers are declared, and the controller is asked which defender only when there is more than one and the effect names none; an unknown token is refused, a copy has the values of what it copies and a copy of an instant or sorcery card is no token.
    use rstest::rstest;

    use super::*;
    use crate::choose::Choice;
    use crate::decision::DecisionKind;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);
    const THIRD: PlayerId = PlayerId(2);

    const SOLDIER: &str = r#"{"Custom":{"name":"Soldier","colors":["White"],"types":["Creature"],"subtypes":["Soldier"],"power":1,"toughness":1}}"#;

    /// Seat 0 controls the Source; the other seats have nothing.
    fn game(seats: usize) -> GameState {
        let mut battlefields = vec![Vec::new(); seats];
        battlefields[0].push(creature("Source", 1, 1));
        state(vec![Vec::new(); seats], battlefields)
    }

    /// The same game in the middle of seat 0's attack.
    fn attacking_game(seats: usize) -> GameState {
        let mut game = game(seats);
        game.combat.attackers_declared = true;
        game
    }

    fn effect(token: &str, extra: &str) -> Effect {
        serde_json::from_str(&format!(r#"{{"CreateToken":{{"token":{token}{extra}}}}}"#)).unwrap()
    }

    fn run_with(
        game: &GameState,
        journal: Vec<(PlayerId, Choice)>,
        effect: &Effect,
    ) -> Result<Run, ResolveError> {
        let source = game
            .object(game.zone(Zone::Battlefield)[0])
            .expect("the source");
        let resolving = Resolving {
            journal,
            ..Resolving::begin(source.id())
        };
        let cx = Cx {
            scope: Scope::announcing(game, ME, source.reference()),
            resolving: &resolving,
        };
        run(&cx, effect)
    }

    fn tokens(run: Run) -> Vec<TokenCreated> {
        let Run::Done {
            events,
            bound,
            snapshots,
            ..
        } = run
        else {
            panic!("the effect is done");
        };
        assert!(bound.is_empty() && snapshots.is_empty());
        events
            .into_iter()
            .map(|event| match event {
                Event::TokenCreated(token) => token,
                other => panic!("only tokens were expected, got {other:?}"),
            })
            .collect()
    }

    #[rstest]
    #[case::one_by_default("", &[ME])]
    #[case::three(r#","count":3"#, &[ME, ME, ME])]
    #[case::nothing(r#","count":0"#, &[])]
    #[case::each_opponent(r#","who":"Opponents""#, &[FOE, THIRD])]
    #[case::counted_per_player(r#","who":"EachPlayer","count":2"#, &[ME, ME, FOE, FOE, THIRD, THIRD])]
    fn each_player_named_gets_the_number_of_tokens_asked_for(
        #[case] extra: &str,
        #[case] controllers: &[PlayerId],
    ) {
        let game = game(3);
        let made = tokens(run_with(&game, Vec::new(), &effect(SOLDIER, extra)).unwrap());
        assert_eq!(
            made.iter().map(|t| t.controller).collect::<Vec<_>>(),
            controllers
        );
        let first = game.next_object().get();
        for (at, token) in made.iter().enumerate() {
            assert_eq!(token.object.get(), first + at as u64, "ids follow on");
            assert_eq!((token.tapped, token.attacking), (false, None));
        }
    }

    #[rstest]
    #[case::one("", 0)]
    #[case::one_named(r#","as":"made""#, 1)]
    #[case::three_named(r#","count":3,"as":"made""#, 3)]
    fn tokens_are_named_for_the_effects_that_follow_only_when_the_effect_says_so(
        #[case] extra: &str,
        #[case] named: usize,
    ) {
        let game = game(2);
        let Run::Done { events, bound, .. } =
            run_with(&game, Vec::new(), &effect(SOLDIER, extra)).unwrap()
        else {
            panic!("a token maker asks nothing");
        };
        if named == 0 {
            assert_eq!(bound.len(), 0);
            return;
        }
        let made: Vec<Target> = events
            .iter()
            .filter_map(|event| match event {
                Event::TokenCreated(token) => Some(Target::Object(ObjectRef {
                    id: token.object,
                    counter: 0,
                })),
                _ => None,
            })
            .collect();
        assert_eq!(made.len(), named);
        assert_eq!(bound, vec![("made".to_owned(), made)]);
    }

    #[test]
    fn a_token_has_the_characteristics_of_its_description() {
        let game = game(2);
        let made =
            tokens(run_with(&game, Vec::new(), &effect(SOLDIER, r#","tapped":true"#)).unwrap());
        let [token] = made.as_slice() else {
            panic!("one token");
        };
        assert!(token.tapped);
        assert_eq!(token.name, "Soldier");
        let def = &token.definition;
        assert_eq!((def.power, def.toughness), (Some(1), Some(1)));
        assert!(def.is_type(mtg_core::card::CardType::Creature));
        assert_eq!(def.subtypes[0].0, "Soldier");
        assert_eq!(def.colors().len(), 1);
    }

    #[rstest]
    #[case::nothing("0", 0)]
    #[case::one("1", 1)]
    #[case::many("7", 7)]
    #[case::never_below_nothing("-3", 0)]
    #[case::the_life_total(r#"{"Life":"You"}"#, 20)]
    fn a_sized_token_is_as_large_as_the_amount_when_it_is_created(
        #[case] size: &str,
        #[case] expected: i32,
    ) {
        let token = format!(
            r#"{{"Sized":{{"size":{size},"token":{{"name":"Horror","types":["Creature"],"subtypes":["Horror"]}}}}}}"#
        );
        let made = tokens(run_with(&game(2), Vec::new(), &effect(&token, "")).unwrap());
        let [token] = made.as_slice() else {
            panic!("one token");
        };
        let def = &token.definition;
        assert_eq!((def.power, def.toughness), (Some(expected), Some(expected)));
    }

    #[test]
    fn a_sized_token_may_have_a_toughness_of_its_own_in_its_definition() {
        let token = r#"{"Sized":{"size":3,"toughness":5,"token":{"name":"Horror","types":["Creature"],"subtypes":["Horror"]}}}"#;
        let made = tokens(run_with(&game(2), Vec::new(), &effect(token, "")).unwrap());
        let [token] = made.as_slice() else {
            panic!("one token");
        };
        let def = &token.definition;
        assert_eq!((def.power, def.toughness), (Some(3), Some(5)));
    }

    #[rstest]
    #[case::treasure("treasure", "Treasure")]
    #[case::clue("clue", "Clue")]
    #[case::food("food", "Food")]
    fn a_predefined_token_is_the_one_in_its_file(#[case] id: &str, #[case] name: &str) {
        let game = game(2);
        let token = format!(r#"{{"Named":"{id}"}}"#);
        let made = tokens(run_with(&game, Vec::new(), &effect(&token, "")).unwrap());
        assert_eq!(made[0].definition.name, name);
        assert!(
            made[0]
                .definition
                .is_type(mtg_core::card::CardType::Artifact)
        );
        assert_eq!(made[0].definition.subtypes[0].0, name);
    }

    #[test]
    fn a_treasure_carries_its_mana_ability() {
        let mut game = game(2);
        let made =
            tokens(run_with(&game, Vec::new(), &effect(r#"{"Named":"treasure"}"#, "")).unwrap());
        crate::fold::apply_event(
            &mut game,
            &crate::events::Event::TokenCreated(made[0].clone()),
        )
        .unwrap();
        let abilities = crate::ability_reader::abilities_of(&game, made[0].object);
        assert_eq!(abilities.len(), 1);
        assert!(abilities[0].1.is_mana_ability());
    }

    #[rstest]
    #[case::a_sorcery(&[CardType::Sorcery], true)]
    #[case::a_kindred_instant(&[CardType::Kindred, CardType::Instant], true)]
    #[case::a_creature(&[CardType::Creature], false)]
    #[case::made_a_creature_by_the_exception(&[CardType::Creature, CardType::Instant], false)]
    #[case::nothing_at_all(&[], false)]
    fn rul6_a_copy_of_no_permanent_makes_no_token(#[case] types: &[CardType], #[case] none: bool) {
        assert_eq!(rul6_no_permanent(&types.iter().copied().collect()), none);
    }

    #[test]
    fn an_unknown_token_is_refused() {
        let error =
            run_with(&game(2), Vec::new(), &effect(r#"{"Named":"shard"}"#, "")).unwrap_err();
        assert!(matches!(error, ResolveError::Invalid(_)), "{error:?}");
    }

    #[rstest]
    #[case::one(1, 1)]
    #[case::three(3, 3)]
    #[case::none(0, 0)]
    fn a_token_that_is_a_copy_has_the_values_of_the_object_it_copies(
        #[case] count: usize,
        #[case] made: usize,
    ) {
        let game = game(2);
        let source = game.zone(Zone::Battlefield)[0];
        let extra = format!(r#","count":{count}"#);
        let tokens = tokens(
            run_with(
                &game,
                Vec::new(),
                &effect(r#"{"CopyOf":{"of":"This"}}"#, &extra),
            )
            .unwrap(),
        );
        assert_eq!(tokens.len(), made);
        for token in &tokens {
            assert_eq!(token.name, "Source");
            assert_eq!(token.copy_of.map(|of| of.id), Some(source));
            assert_eq!(token.definition.power, Some(1));
        }
    }

    #[test]
    fn the_exceptions_of_a_copy_are_part_of_its_values() {
        let game = game(2);
        let tokens = tokens(
            run_with(
                &game,
                Vec::new(),
                &effect(
                    r#"{"CopyOf":{"of":"This","except":[{"AddSubtype":"Illusion"},{"AddKeyword":"Haste"}]}}"#,
                    "",
                ),
            )
            .unwrap(),
        );
        let [token] = tokens.as_slice() else {
            panic!("one token");
        };
        assert_eq!(
            token.definition.subtypes,
            [mtg_core::card::Subtype("Illusion".into())]
        );
        assert_eq!(
            crate::ability_reader::printed_rules(&token.definition).count(),
            1
        );
    }

    #[rstest]
    #[case::kept(r#"{"CopyOf":{"of":"This"}}"#, true)]
    #[case::kept_with_exceptions(
        r#"{"CopyOf":{"of":"This","except":[{"AddKeyword":"Haste"}]}}"#,
        true
    )]
    #[case::dropped(r#"{"CopyOf":{"of":"This","no_mana_cost":true}}"#, false)]
    #[case::dropped_with_exceptions(
        r#"{"CopyOf":{"of":"This","except":[{"SetColors":["White"]}],"no_mana_cost":true}}"#,
        false
    )]
    fn a_copy_keeps_the_mana_cost_unless_the_effect_says_it_has_none(
        #[case] token: &str,
        #[case] has_cost: bool,
    ) {
        let cost = mtg_core::mana::ManaCost::parse("{1}{W}").unwrap();
        let card = Arc::new(
            mtg_cards::CardDefinition::new("Costed")
                .with_type(mtg_core::card::CardType::Creature)
                .with_power_toughness(1, 1)
                .with_mana_cost(cost.clone()),
        );
        let game = state(vec![Vec::new(); 2], vec![vec![card], Vec::new()]);
        let made = tokens(run_with(&game, Vec::new(), &effect(token, "")).unwrap());
        let [copy] = made.as_slice() else {
            panic!("one token");
        };
        assert_eq!(copy.definition.mana_cost, has_cost.then_some(cost));
        assert_eq!(copy.definition.mana_value(), if has_cost { 2 } else { 0 });
    }

    #[test]
    fn a_modification_that_is_no_exception_is_refused() {
        let error = run_with(
            &game(2),
            Vec::new(),
            &effect(r#"{"CopyOf":{"of":"This","except":["SwitchPT"]}}"#, ""),
        )
        .unwrap_err();
        assert!(matches!(error, ResolveError::Unsupported(_)), "{error:?}");
    }

    #[test]
    fn a_dead_player_gets_no_token() {
        let mut game = game(3);
        game.players[2].status =
            crate::player::PlayerStatus::Lost(crate::player::LossReason::Conceded);
        let made =
            tokens(run_with(&game, Vec::new(), &effect(SOLDIER, r#","who":"Opponents""#)).unwrap());
        assert_eq!(made.iter().map(|t| t.controller).collect::<Vec<_>>(), [FOE]);
    }

    #[test]
    fn the_only_defender_is_attacked_without_a_question() {
        let game = attacking_game(2);
        let made = tokens(
            run_with(
                &game,
                Vec::new(),
                &effect(SOLDIER, r#","count":2,"attacking":true"#),
            )
            .unwrap(),
        );
        assert_eq!(made.len(), 2);
        assert!(
            made.iter()
                .all(|t| t.attacking == Some(AttackTarget::Player(FOE)))
        );
    }

    /// The attackers among the shares of `asked`, first to last.
    fn at_each(asked: &crate::decision::Decision, shares: &[u32]) -> Choice {
        let DecisionKind::DivideAmount(options) = &asked.kind else {
            panic!("a division");
        };
        Choice::Division(
            options
                .among
                .iter()
                .copied()
                .zip(shares.iter().copied())
                .collect(),
        )
    }

    fn asked(
        game: &GameState,
        answers: &[(PlayerId, Choice)],
        effect: &Effect,
    ) -> crate::decision::Decision {
        match run_with(game, answers.to_vec(), effect).unwrap() {
            Run::Ask(decision) => {
                assert_eq!(decision.player, ME);
                decision
            }
            other => panic!("the controller chooses: {other:?}"),
        }
    }

    #[rstest]
    #[case::all_at_one(&[200, 0], 200)]
    #[case::all_at_the_other(&[0, 200], 200)]
    #[case::shared(&[120, 80], 200)]
    #[case::one_each(&[1, 1], 2)]
    fn tokens_alike_are_asked_about_in_one_question(#[case] shares: &[u32], #[case] count: u32) {
        let game = attacking_game(3);
        let attacking = effect(SOLDIER, &format!(r#","count":{count},"attacking":true"#));
        let question = asked(&game, &[], &attacking);
        let DecisionKind::DivideAmount(options) = &question.kind else {
            panic!("a division");
        };
        assert_eq!(options.total, count);
        assert_eq!(options.among, [Target::Player(FOE), Target::Player(THIRD)]);
        assert!(!options.can_cancel);
        assert_eq!(options.least(), 0);
        let answer = (ME, at_each(&question, shares));
        let made = tokens(run_with(&game, vec![answer], &attacking).unwrap());
        let aims: Vec<_> = made.iter().map(|token| token.attacking).collect();
        let expected: Vec<_> = [FOE, THIRD]
            .into_iter()
            .zip(shares)
            .flat_map(|(seat, share)| {
                std::iter::repeat_n(Some(AttackTarget::Player(seat)), *share as usize)
            })
            .collect();
        assert_eq!(aims, expected);
    }

    #[test]
    fn a_token_alone_keeps_the_question_for_one() {
        let game = attacking_game(3);
        let attacking = effect(SOLDIER, r#","attacking":true"#);
        let DecisionKind::ChooseOption(options) = asked(&game, &[], &attacking).kind else {
            panic!("a choice of option");
        };
        let seats = [FOE, THIRD];
        assert_eq!(options.options, seats.map(ChoiceOption::Player));
        for (at, seat) in seats.into_iter().enumerate() {
            let made = tokens(run_with(&game, vec![(ME, Choice::Option(at))], &attacking).unwrap());
            assert_eq!(made[0].attacking, Some(AttackTarget::Player(seat)));
        }
    }

    /// Copies of the two creatures of seat 0, two of each: two kinds.
    #[test]
    fn several_kinds_are_offered_one_target_together_and_else_a_question_each() {
        let mut game = state(
            vec![Vec::new(); 3],
            vec![
                vec![creature("Source", 1, 1), creature("Bear", 2, 2)],
                Vec::new(),
                Vec::new(),
            ],
        );
        game.combat.attackers_declared = true;
        let copies: Effect = serde_json::from_str(
            r#"{"CreateToken":{"token":{"CopyOf":{"of":{"Each":[{"Type":"Creature"}]}}},"count":2,"attacking":true}}"#,
        )
        .unwrap();
        let question = asked(&game, &[], &copies);
        let DecisionKind::ChooseOption(options) = &question.kind else {
            panic!("a choice of option: {question:?}");
        };
        let each = options.options.len() - 1;
        assert_eq!(
            options.options[each],
            ChoiceOption::Label("Choose for each kind of token".into())
        );
        let made = tokens(run_with(&game, vec![(ME, Choice::Option(1))], &copies).unwrap());
        assert!(made.len() > 2);
        assert!(
            made.iter()
                .all(|t| t.attacking == Some(AttackTarget::Player(THIRD)))
        );
        // Each kind on its own: one of each at either.
        let mut answers = vec![(ME, Choice::Option(each))];
        let made = loop {
            match run_with(&game, answers.clone(), &copies).unwrap() {
                Run::Ask(question) => answers.push((ME, at_each(&question, &[1, 1]))),
                done => break tokens(done),
            }
        };
        assert_eq!(answers.len(), 1 + made.len() / 2);
        for pair in made.chunks(2) {
            let aims: Vec<_> = pair.iter().map(|token| token.attacking).collect();
            let seats = [FOE, THIRD].map(|seat| Some(AttackTarget::Player(seat)));
            assert_eq!(aims, seats);
        }
    }

    #[rstest]
    #[case::too_few(&[1, 0])]
    #[case::too_many(&[2, 1])]
    #[case::someone_left_out(&[2])]
    fn an_answer_that_does_not_share_all_tokens_is_refused(#[case] shares: &[u32]) {
        let game = attacking_game(3);
        let attacking = effect(SOLDIER, r#","count":2,"attacking":true"#);
        let question = asked(&game, &[], &attacking);
        let answer = (ME, at_each(&question, shares));
        assert!(run_with(&game, vec![answer], &attacking).is_err());
    }

    /// A named defender is attacked without a question while the controller may attack it (CR 508.4a); one the
    /// controller cannot attack leaves the tokens attacking nothing.
    #[rstest]
    #[case::an_opponent_named(3, r#""Opponents""#, Some(AttackTarget::Player(FOE)))]
    #[case::the_controller_itself(3, r#""You""#, None)]
    #[case::two_seats(2, r#""Opponents""#, Some(AttackTarget::Player(FOE)))]
    #[case::four_seats(4, r#""Opponents""#, Some(AttackTarget::Player(FOE)))]
    fn e16c_a_named_defender_is_attacked_without_a_question(
        #[case] seats: usize,
        #[case] against: &str,
        #[case] aim: Option<AttackTarget>,
    ) {
        let extra = format!(r#","count":2,"tapped":true,"attacking":true,"against":{against}"#);
        let made =
            tokens(run_with(&attacking_game(seats), Vec::new(), &effect(SOLDIER, &extra)).unwrap());
        assert_eq!(made.len(), 2);
        assert!(made.iter().all(|t| t.tapped && t.attacking == aim));
    }

    #[test]
    fn e16c_a_named_defender_outside_the_attack_is_not_attacked() {
        let made = tokens(
            run_with(
                &game(3),
                Vec::new(),
                &effect(SOLDIER, r#","attacking":true,"against":"Opponents""#),
            )
            .unwrap(),
        );
        assert_eq!(made[0].attacking, None);
    }

    #[test]
    fn tokens_do_not_attack_before_attackers_are_declared_or_on_another_turn() {
        let attacking = effect(SOLDIER, r#","attacking":true"#);
        // No attack is under way.
        let made = tokens(run_with(&game(3), Vec::new(), &attacking).unwrap());
        assert_eq!(made[0].attacking, None);
        // The opponents make them during seat 0's attack: it is not their attack.
        let made = tokens(
            run_with(
                &attacking_game(3),
                Vec::new(),
                &effect(SOLDIER, r#","who":"Opponents","attacking":true"#),
            )
            .unwrap(),
        );
        assert!(made.iter().all(|t| t.attacking.is_none()));
    }
}
