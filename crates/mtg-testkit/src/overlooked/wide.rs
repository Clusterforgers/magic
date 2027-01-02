//! A wide set of legal answers to a question, made from what the engine offers and never from the lists the bots
//! compare: the families of an attack, a block, a play or a choice in turn up to a bound, then random answers.

use std::fmt::Write;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{
    CardsChoice, CardsOptions, CostsChoice, CountersChoice, CountersOptions, DivideChoice,
    DivideOptions, ModeChoice, ModeOptions, NumberChoice, NumberOptions, OptionChoice, OrderChoice,
    ReplacementChoice, ScryChoice, Target, TargetChoice, TargetOptions, TriggersChoice,
    YesNoChoice,
};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{
    Answer, AttackOptions, BlockOptions, DamageOptions, DecisionKind, MulliganChoice, PayChoice,
    PriorityAction, PriorityOptions,
};
use mtg_engine::rng::GameRng;
use mtg_engine::{Decision, Engine, GameState};

use crate::bot::{RandomBot, priority_actions, w11a_declaration};

/// A declaration of attackers.
type Attack = Vec<(ObjectId, AttackTarget)>;
/// A declaration of blockers.
type Blocks = Vec<(ObjectId, ObjectId)>;

/// The substream of the random answers.
const RANDOM: u64 = 0x0071_DE00;

/// Random answers asked for beside the families.
const RANDOMS: usize = 12;

/// The most cards or modes whose every subset is an answer of its own.
const SUBSETS: usize = 4;

/// The legal answers found for one question.
#[derive(Debug, Clone)]
pub struct Wide {
    /// The answer the bot gave, then the others, no two that do the same.
    pub answers: Vec<Answer>,
    /// Different legal answers found before the bound cut them.
    pub found: usize,
}

/// The answers to `decision`, pending in `engine`, to compare with `chosen`: at most `most` others, those of a crowd
/// drawn from `seed`. Each was taken by the engine; two that differ in which of two like objects they name count as
/// one.
pub fn wide(engine: &Engine, decision: &Decision, chosen: &Answer, most: usize, seed: u64) -> Wide {
    let state = engine.state();
    let mut rng = GameRng::substream(seed, RANDOM);
    let mut families = families(decision, chosen, &mut rng);
    let mut random = RandomBot::new(seed, RANDOM + 1);
    let mut drawn: Vec<Answer> = (0..RANDOMS).map(|_| random.choose(decision)).collect();
    // Mana made for nothing only has the policy asked once more: what looks like its gain is the play made then.
    drawn.retain(|answer| !matches!(answer, Answer::Priority(PriorityAction::ActivateMana(_))));
    families.push(drawn);
    let mut keys = vec![key(state, chosen)];
    let mut kept = vec![chosen.clone()];
    let mut found = 1;
    // One of each family in turn, so that a crowd of single attackers leaves room for the others.
    let longest = families.iter().map(Vec::len).max().unwrap_or(0);
    for at in 0..longest {
        for family in &families {
            let Some(answer) = family.get(at) else {
                continue;
            };
            let key = key(state, answer);
            if keys.contains(&key) || engine.clone().apply(answer.clone()).is_err() {
                continue;
            }
            keys.push(key);
            found += 1;
            if kept.len() <= most {
                kept.push(answer.clone());
            }
        }
    }
    Wide {
        answers: kept,
        found,
    }
}

/// The families of answers to `decision`, each in a random order.
fn families(decision: &Decision, chosen: &Answer, rng: &mut GameRng) -> Vec<Vec<Answer>> {
    let mut families = match &decision.kind {
        DecisionKind::Priority(options) => vec![plays(options)],
        DecisionKind::DeclareAttackers(options) => attacks(options, chosen),
        DecisionKind::DeclareBlockers(options) => blocks(options, chosen),
        DecisionKind::ChooseTargets(options) => targets(options, chosen),
        DecisionKind::ChooseMode(options) => vec![modes(options)],
        DecisionKind::ChooseNumber(options) => vec![numbers(options)],
        DecisionKind::ChooseOption(options) => vec![
            (0..options.options.len())
                .map(|at| Answer::ChooseOption(OptionChoice(at)))
                .collect(),
        ],
        DecisionKind::YesNo(_) => vec![
            [true, false]
                .map(|yes| Answer::YesNo(YesNoChoice(yes)))
                .to_vec(),
        ],
        DecisionKind::ChooseCosts(options) => {
            let costs: Vec<usize> = options.optional.iter().map(|cost| cost.index).collect();
            let sets = subsets(&costs, 0, costs.len());
            let answer = |set| Answer::ChooseCosts(CostsChoice::Costs(set));
            vec![sets.into_iter().map(answer).collect()]
        }
        DecisionKind::ChooseCards(options) => cards(options, chosen),
        DecisionKind::Discard(options) => {
            let held = match chosen {
                Answer::Discard(held) => held.as_slice(),
                _ => &[],
            };
            let sets = swaps(&options.hand, held);
            vec![sets.into_iter().map(Answer::Discard).collect()]
        }
        DecisionKind::BottomCards(options) => {
            let held = match chosen {
                Answer::BottomCards(held) => held.as_slice(),
                _ => &[],
            };
            let sets = swaps(&options.hand, held);
            vec![sets.into_iter().map(Answer::BottomCards).collect()]
        }
        DecisionKind::Scry(options) => vec![
            subsets(&options.cards, 0, options.cards.len())
                .into_iter()
                .map(|top| {
                    let under = |id: &ObjectId| !top.contains(id);
                    let bottom = options.cards.iter().copied().filter(under).collect();
                    Answer::Scry(ScryChoice { top, bottom })
                })
                .collect(),
        ],
        DecisionKind::OrderCards(options) => {
            let back = options.cards.iter().rev().copied().collect();
            vec![vec![
                Answer::OrderCards(OrderChoice(options.cards.clone())),
                Answer::OrderCards(OrderChoice(back)),
            ]]
        }
        DecisionKind::OrderTriggers(options) => {
            let order: Vec<usize> = (0..options.triggers.len()).collect();
            let back = order.iter().rev().copied().collect();
            vec![vec![
                Answer::OrderTriggers(TriggersChoice(order)),
                Answer::OrderTriggers(TriggersChoice(back)),
            ]]
        }
        DecisionKind::ChooseReplacement(options) => vec![
            (0..options.candidates.len())
                .map(|at| Answer::ChooseReplacement(ReplacementChoice(at)))
                .collect(),
        ],
        DecisionKind::DivideAmount(options) => {
            vec![shares(options)]
        }
        DecisionKind::RemoveCounters(options) => vec![counters(options)],
        DecisionKind::AssignDamage(options) => vec![damage(options)],
        DecisionKind::PayMana(options) if options.auto_available => {
            vec![vec![Answer::PayMana(PayChoice::Auto)]]
        }
        DecisionKind::Mulligan(_) => vec![vec![
            Answer::Mulligan(MulliganChoice::Keep),
            Answer::Mulligan(MulliganChoice::Mulligan),
        ]],
        _ => Vec::new(),
    };
    for family in &mut families {
        rng.shuffle(family);
    }
    // Nothing done at all is always compared.
    let idle = match &decision.kind {
        DecisionKind::Priority(_) => Some(Answer::Priority(PriorityAction::Pass)),
        DecisionKind::DeclareAttackers(options) => {
            Some(Answer::DeclareAttackers(options.legal_attack()))
        }
        DecisionKind::DeclareBlockers(options) => {
            Some(Answer::DeclareBlockers(options.legal_blocks()))
        }
        _ => None,
    };
    families.insert(0, idle.into_iter().collect());
    families
}

/// Every play the engine offers, those no bot lists included; mana abilities alone and taking a payment back change
/// nothing a play does not.
fn plays(options: &PriorityOptions) -> Vec<Answer> {
    let mut plays = priority_actions(options);
    plays.retain(|play| !matches!(play, PriorityAction::ActivateMana(_)));
    plays.extend(
        options
            .unlockable
            .iter()
            .map(|door| PriorityAction::UnlockDoor(door.card, door.face)),
    );
    plays.extend(
        options
            .endable
            .iter()
            .map(|end| PriorityAction::EndEffect(end.effect)),
    );
    plays.extend(
        options
            .ignorable
            .iter()
            .map(|ignored| PriorityAction::IgnoreEffect(ignored.object)),
    );
    plays.extend(
        options
            .r114_payable
            .iter()
            .map(|paid| PriorityAction::R114PayToDo(paid.effect)),
    );
    plays.into_iter().map(Answer::Priority).collect()
}

/// The attackers `answer` declares.
pub fn attack_of(answer: &Answer) -> &[(ObjectId, AttackTarget)] {
    match answer {
        Answer::DeclareAttackers(attackers) | Answer::DeclareExerting { attackers, .. } => {
            attackers
        }
        _ => &[],
    }
}

/// The attacks: each creature alone at each defender; the chosen attack with one creature more, less or sent
/// elsewhere; the chosen attack and every creature at each defender; groups split off to each defender; the chosen
/// attack with a creature exerted or another enlisted. Those on permanents come as the first family.
fn attacks(options: &AttackOptions, chosen: &Answer) -> Vec<Vec<Answer>> {
    let base = attack_of(chosen).to_vec();
    let mut defenders: Vec<AttackTarget> = Vec::new();
    for option in &options.attackers {
        for defender in &option.defenders {
            if !defenders.contains(defender) {
                defenders.push(*defender);
            }
        }
    }
    let may = |object: ObjectId, at: AttackTarget| {
        options
            .attackers
            .iter()
            .any(|option| option.object == object && option.defenders.contains(&at))
    };
    let (mut alone, mut changed, mut whole, mut split) = (vec![], vec![], vec![], vec![]);
    for option in &options.attackers {
        let object = option.object;
        let others: Attack = base
            .iter()
            .copied()
            .filter(|(id, _)| *id != object)
            .collect();
        if others.len() < base.len() {
            changed.push(others.clone());
        }
        for defender in &option.defenders {
            alone.push(vec![(object, *defender)]);
            let mut moved = others.clone();
            moved.push((object, *defender));
            changed.push(moved);
        }
    }
    let everyone: Attack = options
        .attackers
        .iter()
        .filter_map(|option| Some((option.object, *option.defenders.first()?)))
        .collect();
    for defender in &defenders {
        for sent in [&base, &everyone] {
            let aim = |(id, at): &(ObjectId, AttackTarget)| {
                (*id, if may(*id, *defender) { *defender } else { *at })
            };
            whole.push(sent.iter().map(aim).collect::<Attack>());
            // The first few and the last few of them at the defender, the others where they were.
            for count in 1..sent.len().min(4) {
                for back in [false, true] {
                    let picked = |at: usize| {
                        if back {
                            at + count >= sent.len()
                        } else {
                            at < count
                        }
                    };
                    let moved = sent.iter().enumerate();
                    let moved = moved.map(|(at, pair)| if picked(at) { aim(pair) } else { *pair });
                    split.push(moved.collect::<Attack>());
                }
            }
        }
    }
    let plain = |attacks: Vec<Attack>| -> Vec<Answer> {
        attacks.into_iter().map(Answer::DeclareAttackers).collect()
    };
    let mut special = Vec::new();
    for option in &options.attackers {
        if !base.iter().any(|(id, _)| *id == option.object) {
            continue;
        }
        if option.exert {
            special.push(w11a_declaration(base.clone(), vec![option.object]));
        }
        for enlisted in &option.r114_enlist {
            special.push(Answer::DeclareExerting {
                attackers: base.clone(),
                exert: Vec::new(),
                bands: Vec::new(),
                r114_enlist: vec![(option.object, *enlisted)],
            });
        }
    }
    // Attacks on permanents are a family of their own, or a crowd of attacks on players leaves no room for them.
    let mut permanents = Vec::new();
    for family in [&mut alone, &mut changed, &mut whole, &mut split] {
        let at_players = |(_, at): &(ObjectId, AttackTarget)| matches!(at, AttackTarget::Player(_));
        let (players, others): (Vec<Attack>, Vec<Attack>) = std::mem::take(family)
            .into_iter()
            .partition(|attack| attack.iter().all(at_players));
        *family = players;
        permanents.extend(others);
    }
    vec![
        plain(permanents),
        plain(alone),
        plain(changed),
        plain(whole),
        plain(split),
        special,
    ]
}

/// The blocks: each creature alone on each attacker, the chosen blocks with one more, one less or one moved, and
/// two or three creatures on one attacker.
fn blocks(options: &BlockOptions, chosen: &Answer) -> Vec<Vec<Answer>> {
    let base: Blocks = match chosen {
        Answer::DeclareBlockers(blocks) => blocks.clone(),
        _ => Vec::new(),
    };
    let (mut alone, mut changed, mut gangs) = (vec![], vec![], vec![]);
    let mut attackers: Vec<ObjectId> = Vec::new();
    for option in &options.blockers {
        let object = option.object;
        let others: Blocks = base
            .iter()
            .copied()
            .filter(|(id, _)| *id != object)
            .collect();
        if others.len() < base.len() {
            changed.push(others.clone());
        }
        for attacker in &option.can_block {
            alone.push(vec![(object, *attacker)]);
            let mut moved = others.clone();
            moved.push((object, *attacker));
            changed.push(moved);
            if !attackers.contains(attacker) {
                attackers.push(*attacker);
            }
        }
    }
    for attacker in attackers {
        let able: Vec<ObjectId> = options
            .blockers
            .iter()
            .filter(|option| option.can_block.contains(&attacker))
            .map(|option| option.object)
            .take(6)
            .collect();
        for set in subsets(&able, 2, 3) {
            let kept = base.iter().copied().filter(|(id, _)| !set.contains(id));
            let ganged = set.iter().map(|id| (*id, attacker));
            gangs.push(kept.chain(ganged.clone()).collect::<Blocks>());
            gangs.push(ganged.collect());
        }
    }
    let plain = |blocks: Vec<Blocks>| -> Vec<Answer> {
        blocks.into_iter().map(Answer::DeclareBlockers).collect()
    };
    vec![plain(alone), plain(changed), plain(gangs)]
}

/// The targets: each alone where one is enough, none where none is needed, and the chosen ones with one more, less or
/// another; a trigger that may go without is also taken off the stack.
fn targets(options: &TargetOptions, chosen: &Answer) -> Vec<Vec<Answer>> {
    let legal = options.c10_dice_choosable();
    let held: &[Target] = match chosen {
        Answer::ChooseTargets(TargetChoice::Targets(held)) => held,
        _ => &[],
    };
    let mut sets: Vec<Vec<Target>> = Vec::new();
    if options.min <= 1 && options.max >= 1 {
        sets.extend(legal.iter().map(|target| vec![*target]));
    }
    if options.min == 0 {
        sets.push(Vec::new());
    }
    let several = if options.max > 1 {
        swaps(legal, held)
    } else {
        Vec::new()
    };
    let answers = |sets: Vec<Vec<Target>>| -> Vec<Answer> {
        let answer = |set| Answer::ChooseTargets(TargetChoice::Targets(set));
        sets.into_iter().map(answer).collect()
    };
    vec![answers(sets), answers(several)]
}

/// The cards: each alone where one is enough, none where none is needed, every one, and the chosen ones with one more,
/// less or another.
fn cards(options: &CardsOptions, chosen: &Answer) -> Vec<Vec<Answer>> {
    let held: &[ObjectId] = match chosen {
        Answer::ChooseCards(CardsChoice(held)) => held,
        _ => &[],
    };
    let mut sets: Vec<Vec<ObjectId>> = Vec::new();
    if options.min <= 1 && options.max >= 1 {
        sets.extend(options.from.iter().map(|id| vec![*id]));
    }
    if options.min == 0 {
        sets.push(Vec::new());
    }
    let several = if options.max > 1 {
        let mut several = swaps(&options.from, held);
        several.push(options.from.clone());
        several
    } else {
        Vec::new()
    };
    let answers = |sets: Vec<Vec<ObjectId>>| -> Vec<Answer> {
        let answer = |set| Answer::ChooseCards(CardsChoice(set));
        sets.into_iter().map(answer).collect()
    };
    vec![answers(sets), answers(several)]
}

/// The modes: every set within the bounds, one mode twice where it may repeat.
fn modes(options: &ModeOptions) -> Vec<Answer> {
    let offered: Vec<usize> = options.modes.iter().map(|mode| mode.index).collect();
    let mut sets = subsets(&offered, options.min as usize, options.max as usize);
    if options.repeat && options.max >= 2 {
        let twice = |index: &usize| vec![*index; options.max.min(3) as usize];
        sets.extend(offered.iter().map(twice));
    }
    sets.retain(|set| !options.none_or_most || set.is_empty() || set.len() == options.max as usize);
    sets.into_iter()
        .map(|set| Answer::ChooseMode(ModeChoice::Modes(set)))
        .collect()
}

/// Every number of a short range; the ends and the middle of a long one.
fn numbers(options: &NumberOptions) -> Vec<Answer> {
    let least = options.min;
    let most = options.max.unwrap_or(least.saturating_add(8)).max(least);
    let picked: Vec<u32> = if most - least <= 12 {
        (least..=most).collect()
    } else {
        let step = (most - least) / 6;
        let steps = (0..6).map(|at| least + at * step);
        steps
            .chain([least + 1, least + 2, most - 1, most])
            .collect()
    };
    picked
        .into_iter()
        .filter(|number| !options.except.contains(number))
        .map(|number| Answer::ChooseNumber(NumberChoice::Number(number)))
        .collect()
}

/// An amount shared among its targets: as much as may be on each of them in turn.
fn shares(options: &DivideOptions) -> Vec<Answer> {
    let (among, least) = (&options.among, options.least());
    let count = u32::try_from(among.len()).unwrap_or(u32::MAX);
    let Some(spare) = options.total.checked_sub(count.saturating_mul(least)) else {
        return Vec::new();
    };
    let most_on = |at: usize| {
        let portion =
            |(i, target): (usize, &Target)| (*target, least + if i == at { spare } else { 0 });
        among.iter().enumerate().map(portion).collect()
    };
    (0..among.len())
        .map(|at| Answer::DivideAmount(DivideChoice::Division(most_on(at))))
        .collect()
}

/// Counters of a cost: as many as may be from each line in turn, the rest from the others in order.
fn counters(options: &CountersOptions) -> Vec<Answer> {
    let first = |at: usize| {
        let mut left = options.total;
        let mut removed = vec![0; options.from.len()];
        let others = (0..removed.len()).filter(|other| *other != at);
        for line in std::iter::once(at).chain(others) {
            removed[line] = options.from[line].count.min(left);
            left -= removed[line];
        }
        Answer::RemoveCounters(CountersChoice::Removed(removed))
    };
    (0..options.from.len()).map(first).collect()
}

/// Combat damage: all of it on each blocker in turn, and lethal damage in the order that starts with each.
fn damage(options: &DamageOptions) -> Vec<Answer> {
    let count = options.blockers.len();
    let mut answers = Vec::new();
    for first in 0..count {
        let mut all: Vec<(ObjectId, u32)> = options.blockers.iter().map(|id| (*id, 0)).collect();
        let mut ordered = all.clone();
        all[first].1 = options.power;
        answers.push(Answer::AssignDamage(all));
        let mut left = options.power;
        for at in (0..count).map(|step| (first + step) % count) {
            let share = left.min(options.lethal.get(at).copied().unwrap_or(left));
            ordered[at].1 = share;
            left -= share;
        }
        if options.excess.is_none() {
            ordered[first].1 += left;
        }
        answers.push(Answer::AssignDamage(ordered));
    }
    answers
}

/// Every subset of `items` of `least` to `most` members; of more than a few items only the sets of the least size
/// that start at each of them.
fn subsets<T: Copy>(items: &[T], least: usize, most: usize) -> Vec<Vec<T>> {
    if items.len() > SUBSETS + 2 {
        let size = least.max(1);
        let from = |at: usize| (0..size).map(move |step| items[(at + step) % items.len()]);
        return (0..items.len()).map(|at| from(at).collect()).collect();
    }
    (0..1_usize << items.len())
        .filter(|set| (least..=most).contains(&(set.count_ones() as usize)))
        .map(|set| {
            let member = |(at, _): &(usize, &T)| set & (1 << at) != 0;
            items
                .iter()
                .enumerate()
                .filter(member)
                .map(|(_, item)| *item)
                .collect()
        })
        .collect()
}

/// `held` with one of `items` more, one less, and one given for another.
fn swaps<T: Copy + PartialEq>(items: &[T], held: &[T]) -> Vec<Vec<T>> {
    let mut sets: Vec<Vec<T>> = Vec::new();
    let others = || items.iter().filter(|item| !held.contains(item));
    for other in others() {
        let mut more = held.to_vec();
        more.push(*other);
        sets.push(more);
    }
    for at in 0..held.len() {
        let mut fewer = held.to_vec();
        fewer.remove(at);
        for other in others() {
            let mut given = fewer.clone();
            given.push(*other);
            sets.push(given);
        }
        sets.push(fewer);
    }
    sets
}

/// What `answer` does, the same for two that differ only in which of two like objects they name.
pub fn key(state: &GameState, answer: &Answer) -> String {
    let like = |id: ObjectId| like(state, id);
    let sorted = |mut words: Vec<String>| {
        words.sort();
        words.join(";")
    };
    let at = |target: &AttackTarget| match target {
        AttackTarget::Player(player) => format!("s{}", player.index()),
        AttackTarget::Planeswalker(id) => like(*id),
    };
    let on = |target: &Target| match target {
        Target::Player(player) => format!("s{}", player.index()),
        Target::Object(object) => like(object.id),
    };
    match answer {
        Answer::Priority(play) => with_likes(state, &format!("{play:?}")),
        Answer::DeclareAttackers(attack) => {
            let pairs = attack
                .iter()
                .map(|(id, to)| format!("{}>{}", like(*id), at(to)));
            sorted(pairs.collect())
        }
        Answer::DeclareBlockers(blocks) => {
            // An attacker blocked twice is not two alike blocked once.
            let pairs = blocks
                .iter()
                .map(|(id, to)| format!("{}>{}", like(*id), to.0));
            sorted(pairs.collect())
        }
        Answer::ChooseTargets(TargetChoice::Targets(targets)) => {
            sorted(targets.iter().map(on).collect())
        }
        Answer::ChooseCards(CardsChoice(cards))
        | Answer::Discard(cards)
        | Answer::BottomCards(cards) => sorted(cards.iter().map(|id| like(*id)).collect()),
        Answer::Scry(piles) => format!(
            "{}|{}",
            sorted(piles.top.iter().map(|id| like(*id)).collect()),
            sorted(piles.bottom.iter().map(|id| like(*id)).collect())
        ),
        other => format!("{other:?}"),
    }
}

/// `text` with each object it numbers replaced by what it is like.
fn with_likes(state: &GameState, text: &str) -> String {
    renamed(text, |id| like(state, id))
}

/// `text` with each `ObjectId(n)` in it replaced by what `name` says.
pub(super) fn renamed(text: &str, name: impl Fn(ObjectId) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("ObjectId(") {
        out.push_str(before);
        let Some((number, tail)) = after.split_once(')') else {
            break;
        };
        match number.parse() {
            Ok(number) => out.push_str(&name(ObjectId(number))),
            Err(_) => out.push_str(number),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

/// What tells `id` from another object at a glance: its name, place, controller and state; a permanent something is
/// attached to is like no other.
fn like(state: &GameState, id: ObjectId) -> String {
    let Some(object) = state.object(id) else {
        return format!("#{}", id.0);
    };
    let zone = object.zone();
    let holder: Option<PlayerId> = object.controller().into();
    let mut words = format!("{} {zone:?} {holder:?}", object.card().name);
    if let Some(permanent) = object.permanent() {
        let counters: Vec<_> = permanent.counters().collect();
        let sick = mtg_engine::keywords::summoning_sick(state, id);
        let host = permanent.attached_to().map(|host| host.id);
        let (tapped, damage) = (permanent.tapped(), permanent.damage());
        let _ = write!(words, " {counters:?} {tapped} {sick} {damage} {host:?}");
        let worn = state
            .zone(mtg_engine::zones::Zone::Battlefield)
            .iter()
            .filter_map(|other| state.object(*other)?.permanent()?.attached_to())
            .any(|host| host.id == id);
        if worn {
            let _ = write!(words, " #{}", id.0);
        }
        if let Some(chars) = mtg_engine::characteristics::characteristics(state, id) {
            let _ = write!(words, " {:?}/{:?}", chars.power, chars.toughness);
        }
    }
    words
}
