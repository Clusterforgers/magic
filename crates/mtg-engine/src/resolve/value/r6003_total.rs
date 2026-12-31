//! The budget of a search or choice whose filter holds `Pred::TotalAtMost` ("any number of creature cards with total
//! mana value 6 or less"): the cards chosen together add up to at most the amount (`CardsTotal`). And the total of a choice
//! that is made whole or not at all ("exactly two cards", "four or more card types among them").

use mtg_cards::refs::{Pred, Selector, TargetSet};
use mtg_cards::value::{Amount, StatKind};
use mtg_core::ids::ObjectId;

use super::{ResolveError, Scope, Seen};
use crate::choose::CardsTotal;

impl Scope<'_> {
    /// The total the filter sets for choosing among the cards, none when it sets no total.
    pub(crate) fn r6003_total(
        &self,
        filter: &Selector,
        from: &[ObjectId],
    ) -> Result<Option<CardsTotal>, ResolveError> {
        let Some((stat, most)) = filter.0.iter().find_map(|pred| match pred {
            Pred::TotalAtMost { stat, most } => Some((*stat, most)),
            _ => None,
        }) else {
            return Ok(None);
        };
        let most = i32::try_from(self.amount_of(most, None)?).unwrap_or(i32::MAX);
        let values = from
            .iter()
            .map(|id| {
                self.state
                    .object(*id)
                    .and_then(|object| self.seen(object.reference()))
                    .and_then(|seen| Self::stat(&seen, stat))
                    .map_or(0, |value| i32::try_from(value).unwrap_or(i32::MAX))
            })
            .collect();
        let stat = if stat == StatKind::Power {
            "power"
        } else {
            "mana value"
        };
        Ok(Some(CardsTotal {
            most,
            exact: false,
            least: false,
            or_none: false,
            kinds: Vec::new(),
            values,
            stat: stat.to_owned(),
        }))
    }

    /// The total a choice of `from` keeps to or takes nothing under `rule`: exactly the `most` cards asked for, or at least
    /// a total power or so many card types among them; none for any other rule.
    pub(crate) fn least_or_none(
        &self,
        rule: &TargetSet,
        from: &[ObjectId],
        most: usize,
    ) -> Result<Option<CardsTotal>, ResolveError> {
        let read = |stat: fn(&Seen<'_>) -> i64| -> Vec<i64> {
            from.iter()
                .map(|id| {
                    self.state
                        .object(*id)
                        .and_then(|object| self.seen(object.reference()))
                        .map_or(0, |seen| stat(&seen))
                })
                .collect()
        };
        let whole = |values: Vec<i64>| -> Vec<i32> {
            (values.into_iter())
                .map(|value| i32::try_from(value).unwrap_or(i32::MAX))
                .collect()
        };
        let amount = |least: &Amount| -> Result<i32, ResolveError> {
            Ok(i32::try_from(self.amount_of(least, None)?).unwrap_or(i32::MAX))
        };
        let (most, values, kinds, stat) = match rule {
            TargetSet::AllOrNone => (
                i32::try_from(most).unwrap_or(i32::MAX),
                vec![1; from.len()],
                Vec::new(),
                "cards",
            ),
            TargetSet::TotalPowerAtLeast(least) => (
                amount(least)?,
                whole(read(|seen| Self::stat(seen, StatKind::Power).unwrap_or(0))),
                Vec::new(),
                "power",
            ),
            TargetSet::CardTypesAtLeast(least) => (
                amount(least)?,
                Vec::new(),
                read(|seen| i64::from(seen.chars.types.bits()))
                    .into_iter()
                    .map(|bits| u32::try_from(bits).unwrap_or(0))
                    .collect(),
                "card types",
            ),
            _ => return Ok(None),
        };
        Ok(Some(CardsTotal {
            most,
            exact: *rule == TargetSet::AllOrNone,
            least: *rule != TargetSet::AllOrNone,
            or_none: true,
            values,
            kinds,
            stat: stat.to_owned(),
        }))
    }
}
