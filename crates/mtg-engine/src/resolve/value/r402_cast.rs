//! The values r40-2 adds for the spell being cast: how many of its targets a selector matches ("for each creature it
//! targets"), read by a cost modifier as the cost is determined (CR 601.2f).

use mtg_cards::refs::{Selector, TargetSpec};

use super::{CastTargets, ResolveError, Scope};
use crate::choose::Target;

/// How a cost modifier reads the targets of a spell that are not announced yet.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Judging<'a> {
    /// The specifications the spell may announce.
    pub(crate) specs: &'a [TargetSpec],
    /// Whether only the targets no choice avoids count, as for an increase; a reduction finds each target it may.
    pub(crate) least: bool,
}

impl Scope<'_> {
    /// How many targets that are `named` the spell being cast takes whatever its player chooses: those announced, and of
    /// each specification still open the fewest it takes beyond its other legal targets.
    pub(super) fn least_targets(
        &self,
        specs: &[TargetSpec],
        named: impl Fn(&Target) -> Result<bool, ResolveError>,
    ) -> Result<usize, ResolveError> {
        let (Some((spell, caster)), Some(cast)) = (self.casting, self.cast_targets) else {
            return Ok(0);
        };
        let mut found = 0usize;
        for (at, spec) in specs.iter().enumerate() {
            if let Some(chosen) = cast.choices.targets.get(at) {
                for target in chosen {
                    found += usize::from(named(target)?);
                }
                continue;
            }
            let fewest = self.amount_of(&spec.bounds.min, None).unwrap_or(0);
            let fewest = usize::try_from(fewest).unwrap_or(0);
            if fewest == 0 {
                continue;
            }
            let mut others = 0usize;
            for target in crate::choose::legal_targets(self.state, spec, spell, caster) {
                others += usize::from(!named(&target)?);
            }
            found += fewest.saturating_sub(others);
        }
        Ok(found)
    }

    /// How many objects `selector` matches among the targets of the spell being cast, each counted once
    /// (`Amount::CastTargetsOf`): before its targets are announced, the most each specification may take among its legal
    /// targets that match for a reduction and the fewest for an increase, so the spell is judged at its cheapest.
    pub(super) fn r402_cast_targets_of(&self, selector: &Selector) -> Result<i64, ResolveError> {
        let (
            Some((spell, caster)),
            Some(CastTargets {
                choices, judging, ..
            }),
        ) = (self.casting, self.cast_targets)
        else {
            return Err(ResolveError::Invalid("no spell is being cast".into()));
        };
        let count = match judging {
            None => {
                let mut found = 0usize;
                for object in choices.targeted_objects() {
                    if object.id != spell && self.selects(selector, object)? {
                        found += 1;
                    }
                }
                found
            }
            Some(Judging { specs, least: true }) => self.least_targets(specs, |target| {
                Ok(match target {
                    Target::Object(object) => {
                        object.id != spell && self.selects(selector, *object)?
                    }
                    Target::Player(_) => false,
                })
            })?,
            Some(Judging { specs, .. }) => {
                let mut found = 0usize;
                for spec in specs {
                    let mut matching = 0usize;
                    for target in crate::choose::legal_targets(self.state, spec, spell, caster) {
                        if let Target::Object(object) = target
                            && object.id != spell
                            && self.selects(selector, object)?
                        {
                            matching += 1;
                        }
                    }
                    let most = spec
                        .bounds
                        .max
                        .as_ref()
                        .and_then(|max| self.amount_of(max, None).ok())
                        .and_then(|max| usize::try_from(max).ok());
                    found += most.map_or(matching, |most| matching.min(most));
                }
                found
            }
        };
        Ok(i64::try_from(count).unwrap_or(i64::MAX))
    }
}
