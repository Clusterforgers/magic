//! Positions in the effect tree.
//!
//! A position is a path of indices. `[2]` is the third effect of the list. An effect that holds lists of
//! effects (`If`, `May`, `Pay`, `Modal`) is entered by a branch: `[2, 1, 0]` is the first effect of the second
//! list of the third effect (the `otherwise` of an `If`, the `unpaid` of a `Pay`). The branches of a `Modal` are the
//! modes chosen, in the order they happen: `[0, 1, 0]` is the first effect of the second mode chosen, which is the
//! same mode as the first one when it was chosen twice. A `RepeatEach` holds its body as branch 0 and runs again at the
//! position `[2, 1]` after each pass: the repeat itself, with no effect index, which begins the next pass. A `RollDice`
//! holds a branch for each row of its table and a `FlipCoin` the list for a win and then the list for a loss.

use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;

use super::Next;

/// The branch of a `RepeatEach` that stands for the start of its next pass: no effect of the body, the repeat itself.
pub(super) const NEXT_PASS: usize = 1;

/// Whether the position is the start of the next pass of a repeat, which holds a branch and no effect index.
pub(crate) const fn is_next_pass(position: &[usize]) -> bool {
    position.len().is_multiple_of(2)
}

/// Whether the effect runs again after its body: a `RepeatEach`, a `FlipCoin` until a loss after its `win` list, or a
/// villainous choice after either option (faced again or done, `w2d_villainous`).
const fn loops(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::RepeatEach { .. }
            | Effect::RepeatWhile { .. }
            | Effect::FlipCoin { until: true, .. }
            | Effect::Clash { until: true, .. }
            | Effect::VillainousChoice { .. }
    )
}

/// The lists of effects inside an effect, in branch order; `chosen` are the modes chosen for a `Modal`.
fn branches<'a>(effect: &'a Effect, chosen: &[usize]) -> Vec<&'a [Effect]> {
    match effect {
        Effect::Modal { modes, .. } => chosen
            .iter()
            .map(|index| modes.get(*index).map_or(&[][..], |m| m.effects.as_slice()))
            .collect(),
        _ => mtg_cards::effect::branches(effect),
    }
}

/// The effect at `position`, if there is one.
pub(crate) fn effect_at<'a>(
    root: &'a [Effect],
    chosen: &[usize],
    position: &[usize],
) -> Option<&'a Effect> {
    let mut list = root;
    let mut path = position;
    loop {
        let (&index, rest) = path.split_first()?;
        let effect = list.get(index)?;
        if rest.is_empty() {
            return Some(effect);
        }
        let (&branch, deeper) = rest.split_first()?;
        if deeper.is_empty() && branch == NEXT_PASS && loops(effect) {
            return Some(effect);
        }
        list = branches(effect, chosen).get(branch).copied()?;
        path = deeper;
    }
}

/// The effects before and after the one at `position` in its own list, if there is one there.
pub(crate) fn ce8_beside<'a>(
    root: &'a [Effect],
    chosen: &[usize],
    position: &[usize],
) -> Option<(&'a [Effect], &'a [Effect])> {
    let mut list = root;
    let mut path = position;
    loop {
        let (&index, rest) = path.split_first()?;
        let effect = list.get(index)?;
        let Some((&branch, deeper)) = rest.split_first() else {
            return Some((list.get(..index)?, list.get(index + 1..)?));
        };
        list = branches(effect, chosen).get(branch).copied()?;
        path = deeper;
    }
}

/// The steps of `later` that happen together with `step`; `None` when it belongs to a group begun in `before`. The steps
/// of a group all join each other, and the first that does not begins the next.
pub(crate) fn ce8_group(
    before: &[Effect],
    step: &Effect,
    later: &[Effect],
    joins: fn(&Effect, &Effect) -> bool,
) -> Option<Vec<Effect>> {
    let mut group: Vec<&Effect> = Vec::new();
    let fits = |group: &[&Effect], next: &Effect| group.iter().all(|one| joins(one, next));
    for one in before.iter().chain([step]) {
        if !fits(&group, one) {
            group.clear();
        }
        group.push(one);
    }
    if group.len() > 1 {
        return None;
    }
    for next in later {
        if !fits(&group, next) {
            break;
        }
        group.push(next);
    }
    Some(group.into_iter().skip(1).cloned().collect())
}

/// The effects that follow the one at `position` in its own list, if there is one there.
pub(crate) fn later<'a>(
    root: &'a [Effect],
    chosen: &[usize],
    position: &[usize],
) -> Option<&'a [Effect]> {
    let mut list = root;
    let mut path = position;
    loop {
        let (&index, rest) = path.split_first()?;
        let effect = list.get(index)?;
        let Some((&branch, deeper)) = rest.split_first() else {
            return list.get(index + 1..);
        };
        list = branches(effect, chosen).get(branch).copied()?;
        path = deeper;
    }
}

/// `position` in the card's own terms (`mtg_cards::effect::branches`): a branch of a `Modal` is the index of its mode
/// on the card, and the start of a repeat's next pass is the repeat itself. `None` where no effect stands.
pub(crate) fn card_path(
    root: &[Effect],
    chosen: &[usize],
    position: &[usize],
) -> Option<Vec<usize>> {
    let at = if is_next_pass(position) {
        position.get(..position.len().checked_sub(1)?)?
    } else {
        position
    };
    effect_at(root, chosen, at)?;
    let mut list = root;
    let mut path = Vec::with_capacity(at.len());
    let mut rest = at;
    while let Some((&index, deeper)) = rest.split_first() {
        path.push(index);
        let Some((&branch, inner)) = deeper.split_first() else {
            break;
        };
        let effect = list.get(index)?;
        path.push(match effect {
            Effect::Modal { .. } => *chosen.get(branch)?,
            _ => branch,
        });
        list = branches(effect, chosen).get(branch).copied()?;
        rest = inner;
    }
    Some(path)
}

/// Whether the repeat is one blow: each of several objects deals its damage and nothing else, which all happens at the
/// same time ("each creature you control deals damage equal to its power to ...", CR 608.2c, 120.4).
fn clread21_one_blow(effect: &Effect) -> bool {
    matches!(effect, Effect::RepeatEach { effects, .. } if matches!(effects.as_slice(), [Effect::DealDamage { .. }]))
}

/// Whether the second effect goes on with the damage of the first: the same source deals as much to someone else, and one
/// of the two is a group ("deals 1 damage to each creature and each player"), which all happens at the same time.
fn clread21_same_blow(first: &Effect, second: &Effect) -> bool {
    const fn group(to: &Ref) -> bool {
        matches!(
            to,
            Ref::Each(_)
                | Ref::EachPlayer
                | Ref::Opponents
                | Ref::OtherPlayers
                | Ref::PlayersWhere { .. }
        )
    }
    let (
        Effect::DealDamage {
            source, to, amount, ..
        },
        Effect::DealDamage {
            source: again,
            to: other,
            amount: as_much,
            ..
        },
    ) = (first, second)
    else {
        return false;
    };
    source == again && amount == as_much && (group(to) || group(other))
}

/// Whether `position` is inside a batch whose events are judged as one, a `Together`, the passes of one blow
/// (`clread21_one_blow`) or its second step (`clread21_same_blow`): in its body, between its passes or before its second
/// step, not at the effect itself nor past it.
pub(crate) fn inside_together(root: &[Effect], chosen: &[usize], position: &[usize]) -> bool {
    let mut list = root;
    let mut path = position;
    while let Some((&index, rest)) = path.split_first() {
        let Some(effect) = list.get(index) else {
            return false;
        };
        if rest.is_empty() {
            return index
                .checked_sub(1)
                .and_then(|before| list.get(before))
                .is_some_and(|before| clread21_same_blow(before, effect));
        }
        if matches!(effect, Effect::Together { .. }) || clread21_one_blow(effect) {
            return true;
        }
        let Some((&branch, deeper)) = rest.split_first() else {
            return false;
        };
        if deeper.is_empty() && branch == NEXT_PASS && loops(effect) {
            return false;
        }
        let Some(inner) = branches(effect, chosen).get(branch).copied() else {
            return false;
        };
        list = inner;
        path = deeper;
    }
    false
}

/// The place among the modes chosen of the mode the position is inside, if it is inside a `Modal`.
pub(crate) fn mode_at(root: &[Effect], chosen: &[usize], position: &[usize]) -> Option<usize> {
    let mut list = root;
    let mut path = position;
    loop {
        let (&index, rest) = path.split_first()?;
        let effect = list.get(index)?;
        let (&branch, deeper) = rest.split_first()?;
        if matches!(effect, Effect::Modal { .. }) {
            return Some(branch);
        }
        list = branches(effect, chosen).get(branch).copied()?;
        path = deeper;
    }
}

/// The effects of the mode chosen that `position` begins when it is the first effect of a mode chosen after the first:
/// each such mode runs in a scope of its own, so a mode chosen twice binds its names again.
pub(crate) fn later_mode_begun<'a>(
    root: &'a [Effect],
    chosen: &[usize],
    position: &[usize],
) -> Option<&'a [Effect]> {
    let (holder, inside) = position.split_at(position.len().checked_sub(2)?);
    let [place, 0] = inside else {
        return None;
    };
    if *place == 0 || holder.is_empty() {
        return None;
    }
    let Some(Effect::Modal { modes, .. }) = effect_at(root, chosen, holder) else {
        return None;
    };
    let mode = modes.get(*chosen.get(*place)?)?;
    Some(mode.effects.as_slice())
}

/// Where the effect after the one at `position` runs: the effect itself again, inside the branch it enters, else the
/// next sibling, else the effect after the one that holds the list. Past the last effect of the root it is the end,
/// one beyond.
pub(crate) fn after(
    root: &[Effect],
    chosen: &[usize],
    position: &[usize],
    next: Next,
) -> Vec<usize> {
    if next == Next::Again {
        return position.to_vec();
    }
    if let Next::Enter(branch) = next {
        // The next pass of a repeat is entered from the repeat.
        let at = if is_next_pass(position) {
            &position[..position.len() - 1]
        } else {
            position
        };
        if let Some(inside) = enter(root, chosen, at, branch) {
            return inside;
        }
    }
    sibling(root, chosen, position)
}

/// The first effect inside the effect at `position`, from `branch` on. The branch of an `If`, `May` or `Pay` is the
/// one it chose and no other; a `Modal` goes on to the next mode chosen that has an effect to run.
fn enter(
    root: &[Effect],
    chosen: &[usize],
    position: &[usize],
    branch: usize,
) -> Option<Vec<usize>> {
    let last = match effect_at(root, chosen, position) {
        Some(Effect::Modal { .. }) => chosen.len(),
        _ => branch + 1,
    };
    (branch..last)
        .map(|at| [position, &[at, 0]].concat())
        .find(|inside| effect_at(root, chosen, inside).is_some())
}

fn sibling(root: &[Effect], chosen: &[usize], position: &[usize]) -> Vec<usize> {
    // Past the next pass of a repeat is past the repeat.
    if is_next_pass(position) {
        return sibling(root, chosen, &position[..position.len() - 1]);
    }
    let mut next = position.to_vec();
    if let Some(last) = next.last_mut() {
        *last += 1;
    }
    if next.len() == 1 || effect_at(root, chosen, &next).is_some() {
        return next;
    }
    let holder = &position[..position.len().saturating_sub(2)];
    // The body of a repeat (the `win` list of a flip until a loss) is done: the repeat begins its next pass. Either option
    // of a villainous choice is its body: the player may face the choice again (`w2d_villainous`).
    if (position.get(holder.len()) == Some(&0)
        && effect_at(root, chosen, holder).is_some_and(loops))
        || (position.get(holder.len()).is_some_and(|branch| *branch < 2)
            && matches!(
                effect_at(root, chosen, holder),
                Some(Effect::VillainousChoice { .. })
            ))
    {
        return [holder, &[NEXT_PASS]].concat();
    }
    // The list is done: on to the next mode chosen if the effect that holds it is a `Modal`, else past that effect.
    if let Some(&branch) = position.get(holder.len())
        && matches!(effect_at(root, chosen, holder), Some(Effect::Modal { .. }))
        && let Some(inside) = enter(root, chosen, holder, branch + 1)
    {
        return inside;
    }
    sibling(root, chosen, holder)
}

#[cfg(test)]
mod tests {
    //! Goal: positions walk the effect tree in the order the effects happen, entering the branch an effect chooses and leaving a list after its last effect, for any nesting, the effects after a position are the rest of its own list, and a modal effect walks the modes chosen in the order chosen, a mode chosen twice twice and a mode with nothing to do not at all, and only the first step of a mode chosen after the first begins a run of its own.
    use super::*;
    use rstest::rstest;

    fn effects(json: &str) -> Vec<Effect> {
        serde_json::from_str(json).unwrap()
    }

    fn tree() -> Vec<Effect> {
        effects(
            r#"[
                {"Draw":{}},
                {"If":{"condition":"YourTurn","then":[{"GainLife":{"amount":1}},{"LoseLife":{"amount":1}}],"otherwise":[{"Draw":{}}]}},
                {"Pay":{"cost":"{1}","paid":[],"unpaid":[{"May":{"effects":[{"Draw":{}}]}}]}},
                {"GainLife":{"amount":2}}
            ]"#,
        )
    }

    /// A modal ability: mode 0 gains life then loses it, mode 1 draws, mode 2 has nothing to do, mode 3 shuffles.
    fn modal() -> Vec<Effect> {
        effects(
            r#"[{"Modal":{"modes":[
                {"effects":[{"GainLife":{"amount":1}},{"LoseLife":{"amount":1}}]},
                {"effects":[{"Draw":{}}]},
                {"effects":[]},
                {"effects":[{"Shuffle":{}}]}
            ]}}]"#,
        )
    }

    fn name(effect: Option<&Effect>) -> String {
        match effect {
            None => "end".to_owned(),
            Some(effect) => serde_json::to_value(effect)
                .unwrap()
                .as_object()
                .and_then(|map| map.keys().next().cloned())
                .unwrap_or_default(),
        }
    }

    #[rstest]
    #[case::the_first_effect(&[0], "Draw")]
    #[case::a_branch_effect(&[1, 0, 1], "LoseLife")]
    #[case::the_other_branch(&[1, 1, 0], "Draw")]
    #[case::nested_two_deep(&[2, 1, 0, 0, 0], "Draw")]
    #[case::the_last_effect(&[3], "GainLife")]
    #[case::past_the_end(&[4], "end")]
    #[case::past_the_end_of_a_branch(&[1, 0, 2], "end")]
    #[case::a_branch_that_does_not_exist(&[0, 0, 0], "end")]
    #[case::a_branch_with_no_effect_index(&[1, 0], "end")]
    #[case::nothing(&[], "end")]
    fn a_position_names_an_effect_or_the_end(#[case] position: &[usize], #[case] expected: &str) {
        assert_eq!(name(effect_at(&tree(), &[], position)), expected);
    }

    #[rstest]
    #[case::a_plain_effect(&[0], &[], Some(&[0][..]))]
    #[case::inside_a_branch(&[1, 0, 1], &[], Some(&[1, 0, 1][..]))]
    #[case::two_deep(&[2, 1, 0, 0, 0], &[], Some(&[2, 1, 0, 0, 0][..]))]
    #[case::past_the_end(&[4], &[], None)]
    #[case::the_first_mode_chosen_is_its_card_mode(&[0, 0, 0], &[3, 1], Some(&[0, 3, 0][..]))]
    #[case::the_second_mode_chosen(&[0, 1, 0], &[3, 1], Some(&[0, 1, 0][..]))]
    #[case::a_mode_chosen_twice(&[0, 1, 1], &[0, 0], Some(&[0, 0, 1][..]))]
    fn a_position_reads_in_the_cards_own_terms(
        #[case] position: &[usize],
        #[case] chosen: &[usize],
        #[case] expected: Option<&[usize]>,
    ) {
        let root = if chosen.is_empty() { tree() } else { modal() };
        assert_eq!(card_path(&root, chosen, position).as_deref(), expected);
    }

    #[rstest]
    #[case::to_the_next_sibling(&[0], Next::Sibling, &[1])]
    #[case::to_the_same_effect(&[1, 0, 2], Next::Again, &[1, 0, 2])]
    #[case::into_then(&[1], Next::Enter(0), &[1, 0, 0])]
    #[case::into_otherwise(&[1], Next::Enter(1), &[1, 1, 0])]
    #[case::within_a_branch(&[1, 0, 0], Next::Sibling, &[1, 0, 1])]
    #[case::out_of_a_branch(&[1, 0, 1], Next::Sibling, &[2])]
    #[case::out_of_the_short_branch(&[1, 1, 0], Next::Sibling, &[2])]
    #[case::into_an_empty_branch_is_past_it(&[2], Next::Enter(0), &[3])]
    #[case::into_a_branch_that_is_not_there(&[2], Next::Enter(5), &[3])]
    #[case::out_of_two_levels(&[2, 1, 0, 0, 0], Next::Sibling, &[3])]
    #[case::into_two_levels(&[2], Next::Enter(1), &[2, 1, 0])]
    #[case::to_the_end(&[3], Next::Sibling, &[4])]
    fn the_next_position_follows_the_branch_or_the_list(
        #[case] position: &[usize],
        #[case] next: Next,
        #[case] expected: &[usize],
    ) {
        assert_eq!(after(&tree(), &[], position, next), expected);
    }

    #[test]
    fn a_walk_that_always_goes_on_visits_every_effect_once_in_order() {
        let tree = tree();
        let mut position = vec![0];
        let mut seen = Vec::new();
        while let Some(effect) = effect_at(&tree, &[], &position) {
            seen.push(name(Some(effect)));
            position = after(&tree, &[], &position, Next::Sibling);
        }
        assert_eq!(seen, ["Draw", "If", "Pay", "GainLife"]);
        assert_eq!(position, [4]);
    }

    #[test]
    fn a_walk_that_enters_every_branch_visits_each_nested_effect_before_the_next_sibling() {
        let tree = tree();
        let mut position = vec![0];
        let mut seen = Vec::new();
        while let Some(effect) = effect_at(&tree, &[], &position) {
            seen.push(name(Some(effect)));
            position = after(&tree, &[], &position, Next::Enter(0));
        }
        // `then` of the If, then the Pay (its `paid` list is empty), then the last effect.
        assert_eq!(
            seen,
            ["Draw", "If", "GainLife", "LoseLife", "Pay", "GainLife"]
        );
    }

    /// The effects a walk of the modal ability visits when `chosen` modes were chosen, entering the first at once.
    fn walk(chosen: &[usize]) -> Vec<String> {
        let tree = modal();
        let mut position = vec![0];
        let mut seen = Vec::new();
        while let Some(effect) = effect_at(&tree, chosen, &position) {
            seen.push(name(Some(effect)));
            position = after(&tree, chosen, &position, Next::Enter(0));
        }
        assert_eq!(position, [1], "the walk ends past the modal effect");
        seen
    }

    #[rstest]
    #[case::no_mode(&[], &["Modal"])]
    #[case::one_mode(&[1], &["Modal", "Draw"])]
    #[case::a_mode_of_two_effects(&[0], &["Modal", "GainLife", "LoseLife"])]
    #[case::two_modes_in_order(&[0, 3], &["Modal", "GainLife", "LoseLife", "Shuffle"])]
    #[case::a_mode_twice(&[1, 1], &["Modal", "Draw", "Draw"])]
    #[case::a_repeat_between_others(&[0, 1, 1, 3], &["Modal", "GainLife", "LoseLife", "Draw", "Draw", "Shuffle"])]
    #[case::a_mode_with_nothing_to_do_is_skipped(&[2, 1], &["Modal", "Draw"])]
    #[case::only_empty_modes(&[2, 2], &["Modal"])]
    #[case::an_empty_mode_in_the_middle(&[0, 2, 3], &["Modal", "GainLife", "LoseLife", "Shuffle"])]
    fn a_modal_effect_walks_the_modes_chosen_in_order(
        #[case] chosen: &[usize],
        #[case] expected: &[&str],
    ) {
        assert_eq!(walk(chosen), expected);
    }

    #[rstest]
    #[case::the_first_mode_chosen(&[0, 0, 0], &[1, 1], None)]
    #[case::the_second_run_of_a_mode(&[0, 1, 0], &[1, 1], Some("Draw"))]
    #[case::the_third_mode_chosen(&[0, 2, 0], &[0, 3, 0], Some("GainLife"))]
    #[case::a_later_step_of_a_mode(&[0, 1, 1], &[0, 0], None)]
    #[case::the_modal_effect_itself(&[0], &[1, 1], None)]
    fn a_later_mode_begins_at_its_first_step(
        #[case] position: &[usize],
        #[case] chosen: &[usize],
        #[case] expected: Option<&str>,
    ) {
        let tree = modal();
        let begun = later_mode_begun(&tree, chosen, position);
        assert_eq!(
            begun.map(|mode| name(mode.first())),
            expected.map(str::to_owned)
        );
    }

    #[rstest]
    #[case::the_modal_effect_itself(true, &[0], &[1, 0], None)]
    #[case::the_first_mode(true, &[0, 0, 1], &[1, 0], Some(0))]
    #[case::the_second_mode_chosen(true, &[0, 1, 0], &[1, 0], Some(1))]
    #[case::the_third_mode_chosen(true, &[0, 2, 0], &[0, 0, 3], Some(2))]
    #[case::no_modal_effect(false, &[1, 0, 0], &[], None)]
    fn the_mode_a_position_is_inside_is_its_place_among_those_chosen(
        #[case] modal_tree: bool,
        #[case] position: &[usize],
        #[case] chosen: &[usize],
        #[case] expected: Option<usize>,
    ) {
        let tree = if modal_tree { modal() } else { tree() };
        assert_eq!(mode_at(&tree, chosen, position), expected);
    }

    /// A repeat of two effects between two others, and a repeat that holds a repeat as its only effect.
    fn repeats() -> Vec<Effect> {
        effects(
            r#"[
                {"Draw":{}},
                {"RepeatEach":{"over":"EachPlayer","as":"p","effects":[{"Draw":{}},{"GainLife":{"amount":1}}]}},
                {"RepeatEach":{"over":"EachPlayer","as":"p","effects":[
                    {"RepeatEach":{"over":"Opponents","as":"q","effects":[{"LoseLife":{"amount":1}}]}}
                ]}},
                {"GainLife":{"amount":2}}
            ]"#,
        )
    }

    /// A die with a table of two rows and a coin, each followed by another effect.
    fn chances() -> Vec<Effect> {
        effects(
            r#"[
                {"RollDice":{"sides":6,"results":[
                    {"from":1,"to":3,"effects":[{"Draw":{}}]},
                    {"from":4,"effects":[{"GainLife":{"amount":1}},{"LoseLife":{"amount":1}}]}
                ]}},
                {"FlipCoin":{"win":[{"Shuffle":{}}],"lose":[{"Mill":{}}]}},
                {"GainLife":{"amount":2}}
            ]"#,
        )
    }

    #[rstest]
    #[case::the_repeat(&[1], "RepeatEach")]
    #[case::the_body(&[1, 0, 1], "GainLife")]
    #[case::the_next_pass_is_the_repeat_itself(&[1, 1], "RepeatEach")]
    #[case::no_pass_after_the_next(&[1, 2], "end")]
    #[case::an_inner_repeat(&[2, 0, 0], "RepeatEach")]
    #[case::the_next_pass_of_an_inner_repeat(&[2, 0, 0, 1], "RepeatEach")]
    #[case::inside_an_inner_repeat(&[2, 0, 0, 0, 0], "LoseLife")]
    fn a_repeat_is_an_effect_and_its_next_pass_is_the_repeat_again(
        #[case] position: &[usize],
        #[case] expected: &str,
    ) {
        assert_eq!(name(effect_at(&repeats(), &[], position)), expected);
    }

    #[rstest]
    #[case::into_the_body(&[1], Next::Enter(0), &[1, 0, 0])]
    #[case::through_the_body(&[1, 0, 0], Next::Sibling, &[1, 0, 1])]
    #[case::the_body_ends_with_the_next_pass(&[1, 0, 1], Next::Sibling, &[1, 1])]
    #[case::the_next_pass_enters_the_body(&[1, 1], Next::Enter(0), &[1, 0, 0])]
    #[case::the_last_pass_goes_past_the_repeat(&[1, 1], Next::Sibling, &[2])]
    #[case::the_first_visit_with_nothing_to_repeat_goes_past(&[1], Next::Sibling, &[2])]
    #[case::the_inner_body_ends_with_its_next_pass(&[2, 0, 0, 0, 0], Next::Sibling, &[2, 0, 0, 1])]
    #[case::the_inner_repeat_done_is_the_next_pass_of_the_outer(&[2, 0, 0, 1], Next::Sibling, &[2, 1])]
    #[case::the_outer_repeat_done(&[2, 1], Next::Sibling, &[3])]
    #[case::an_inner_next_pass_enters_the_inner_body(&[2, 0, 0, 1], Next::Enter(0), &[2, 0, 0, 0, 0])]
    fn the_next_position_follows_the_passes_of_a_repeat(
        #[case] position: &[usize],
        #[case] next: Next,
        #[case] expected: &[usize],
    ) {
        assert_eq!(after(&repeats(), &[], position, next), expected);
    }

    #[rstest]
    #[case::the_low_row(&[0], Next::Enter(0), &[0, 0, 0])]
    #[case::the_high_row(&[0], Next::Enter(1), &[0, 1, 0])]
    #[case::inside_the_high_row(&[0, 1, 0], Next::Sibling, &[0, 1, 1])]
    #[case::out_of_the_high_row(&[0, 1, 1], Next::Sibling, &[1])]
    #[case::out_of_the_low_row(&[0, 0, 0], Next::Sibling, &[1])]
    #[case::no_row_holds_the_total(&[0], Next::Sibling, &[1])]
    #[case::a_row_that_is_not_there(&[0], Next::Enter(2), &[1])]
    #[case::a_won_flip(&[1], Next::Enter(0), &[1, 0, 0])]
    #[case::a_lost_flip(&[1], Next::Enter(1), &[1, 1, 0])]
    #[case::out_of_a_lost_flip(&[1, 1, 0], Next::Sibling, &[2])]
    fn a_roll_enters_the_row_of_its_total_and_a_flip_the_list_of_its_result(
        #[case] position: &[usize],
        #[case] next: Next,
        #[case] expected: &[usize],
    ) {
        assert_eq!(after(&chances(), &[], position, next), expected);
    }

    /// A flip until a loss with a list for each result, between two effects.
    fn c8_vote_until_flip() -> Vec<Effect> {
        effects(
            r#"[
                {"Draw":{}},
                {"FlipCoin":{"until":true,"win":[{"Shuffle":{}},{"Draw":{}}],"lose":[{"Mill":{}}]}},
                {"GainLife":{"amount":2}}
            ]"#,
        )
    }

    #[rstest]
    #[case::a_won_flip_enters_the_win_list(&[1], Next::Enter(0), &[1, 0, 0])]
    #[case::the_win_list_ends_with_the_flip_again(&[1, 0, 1], Next::Sibling, &[1, 1])]
    #[case::the_flip_again_is_the_flip(&[1, 1], Next::Again, &[1, 1])]
    #[case::a_won_flip_again_enters_the_win_list(&[1, 1], Next::Enter(0), &[1, 0, 0])]
    #[case::a_lost_flip_again_enters_the_lose_list(&[1, 1], Next::Enter(1), &[1, 1, 0])]
    #[case::the_lose_list_ends_past_the_flip(&[1, 1, 0], Next::Sibling, &[2])]
    #[case::a_first_lost_flip(&[1], Next::Enter(1), &[1, 1, 0])]
    fn c8_vote_a_flip_until_a_loss_comes_back_after_each_win(
        #[case] position: &[usize],
        #[case] next: Next,
        #[case] expected: &[usize],
    ) {
        let root = c8_vote_until_flip();
        assert_eq!(after(&root, &[], position, next), expected);
        assert_eq!(name(effect_at(&root, &[], &[1, 1])), "FlipCoin");
    }

    #[test]
    fn a_walk_through_three_passes_visits_the_body_each_time_and_ends_past_the_repeat() {
        let tree = repeats();
        let mut position = vec![1];
        let mut seen = Vec::new();
        let mut passes = 0;
        while let Some(effect) = effect_at(&tree, &[], &position) {
            let repeat = name(Some(effect)) == "RepeatEach" && position.len() <= 2;
            seen.push(name(Some(effect)));
            if repeat {
                passes += 1;
            }
            // The repeat enters its body for three passes, then goes on.
            let next = if repeat && passes <= 3 {
                Next::Enter(0)
            } else {
                Next::Sibling
            };
            position = after(&tree, &[], &position, next);
            if position == [2] {
                break;
            }
        }
        assert_eq!(
            seen,
            [
                "RepeatEach",
                "Draw",
                "GainLife",
                "RepeatEach",
                "Draw",
                "GainLife",
                "RepeatEach",
                "Draw",
                "GainLife",
                "RepeatEach"
            ]
        );
        assert_eq!(position, [2]);
    }

    #[rstest]
    #[case::the_top_list(&[0], Some(3))]
    #[case::inside_a_branch(&[1, 0, 0], Some(1))]
    #[case::the_last_of_a_branch(&[1, 0, 1], Some(0))]
    #[case::deep_in_a_branch(&[2, 1, 0, 0, 0], Some(0))]
    #[case::the_last_of_the_top_list(&[3], Some(0))]
    #[case::past_the_list(&[4], None)]
    #[case::a_branch_that_is_not_there(&[0, 0, 0], None)]
    fn the_effects_after_a_position_are_the_rest_of_its_list(
        #[case] position: &[usize],
        #[case] after: Option<usize>,
    ) {
        let tree = tree();
        assert_eq!(later(&tree, &[], position).map(<[Effect]>::len), after);
    }

    /// A damage step to `to`, from this source, of this amount.
    fn hit(to: &str, amount: u32) -> String {
        format!(r#"{{"DealDamage":{{"to":{to},"amount":{amount}}}}}"#)
    }

    const CREATURES: &str = r#"{"Each":[{"Type":"Creature"}]}"#;

    #[rstest]
    #[case::creatures_and_players([CREATURES, r#""EachPlayer""#], 1, true)]
    #[case::a_target_and_its_creatures([r#"{"Target":0}"#, CREATURES], 1, true)]
    #[case::another_amount([CREATURES, r#""EachPlayer""#], 2, false)]
    #[case::two_targets([r#"{"Target":0}"#, r#"{"Target":1}"#], 1, false)]
    fn clread21_a_second_step_of_the_same_damage_to_a_group_goes_on_with_the_batch(
        #[case] to: [&str; 2],
        #[case] second: u32,
        #[case] one: bool,
    ) {
        let list = effects(&format!(
            r#"[{{"Draw":{{}}}},{},{},{{"Draw":{{}}}}]"#,
            hit(to[0], 1),
            hit(to[1], second)
        ));
        let open: Vec<bool> = (0..5)
            .map(|at| inside_together(&list, &[], &[at]))
            .collect();
        assert_eq!(open, [false, false, one, false, false]);
    }

    #[rstest]
    #[case::damage_alone(&[r#"{"DealDamage":{"source":{"Bound":"c"},"to":{"Target":0},"amount":1}}"#], true)]
    #[case::damage_and_more(&[r#"{"DealDamage":{"source":{"Bound":"c"},"to":{"Target":0},"amount":1}}"#, r#"{"Draw":{}}"#], false)]
    #[case::no_damage(&[r#"{"LoseLife":{"amount":1}}"#], false)]
    fn clread21_the_passes_of_a_repeat_that_only_deals_damage_are_one_batch(
        #[case] body: &[&str],
        #[case] one: bool,
    ) {
        let list = effects(&format!(
            r#"[{{"RepeatEach":{{"over":{CREATURES},"as":"c","effects":[{}]}}}},{{"Draw":{{}}}}]"#,
            body.join(",")
        ));
        let at = |position: &[usize]| inside_together(&list, &[], position);
        assert_eq!((at(&[0, 0, 0]), at(&[0, NEXT_PASS])), (one, one));
        assert!(!at(&[0]) && !at(&[1]), "not before it nor after it");
    }
}
