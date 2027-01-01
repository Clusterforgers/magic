//! What follows a prevention (CR 615.5): "prevent that damage. You gain that much life" happens once, right after the
//! damage of one time is prevented, and reads the whole of it, not once for each player and permanent the damage would
//! have been dealt to. Effects that name the recipient ("put that many +1/+1 counters on it") happen for each recipient,
//! effects that name the source ("deals that much damage to that creature") for each source, and effects that read no
//! amount ("put an incarnation counter on ~") for each source as well.

use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;
use mtg_cards::trigger::TriggerPattern;
use serde_json::Value;

use super::w5d_instead::Ran;
use super::{Candidate, Item, Origin, Pass, Slot, slots_of};
use crate::combat::DamageTarget;
use crate::decision::Decision;
use crate::events::Event;
use mtg_core::ids::ObjectId;

/// Has a trigger these steps set off at once say what did: "whenever damage is prevented this way", where a step a player
/// takes says "when you do" (`wording`). The name stands for nobody, so the pattern never matches an event.
fn clwhen_says_prevented(event: &mut Event) {
    if let Event::DelayedTriggerCreated(created) = event
        && created.when == TriggerPattern::AnyOf(Vec::new())
    {
        created.when = TriggerPattern::DamagePrevented {
            who: Ref::Bound(crate::wording::THIS_WAY.to_owned()),
        };
    }
}

/// Damage one effect prevented in the batch, with the steps that follow it.
#[derive(Debug, Clone)]
pub(super) struct Prevented {
    candidate: Candidate,
    effects: Vec<Effect>,
    reads: Reads,
    source: ObjectId,
    target: DamageTarget,
    amount: u32,
    applied: Vec<Origin>,
}

/// What the steps after a prevention read of the damage prevented.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Reads {
    recipient: bool,
    source: bool,
    amount: bool,
}

/// The fields of the rules data that hold a number: "Triggering" is the amount there and the recipient elsewhere.
const NUMBERS: [&str; 13] = [
    "amount",
    "count",
    "most",
    "min",
    "max",
    "left",
    "right",
    "by",
    "power",
    "toughness",
    "times",
    "Sum",
    "Difference",
];

/// The amounts whose `of` is a number too.
const SCALED: [&str; 4] = ["Times", "Half", "Quotient", "HalfUp"];

impl Reads {
    fn of(effects: &[Effect]) -> Reads {
        let mut reads = Reads::default();
        match serde_json::to_value(effects) {
            Ok(value) => reads.gather(&value, false),
            Err(_) => reads.recipient = true,
        }
        reads
    }

    fn gather(&mut self, value: &Value, number: bool) {
        match value {
            Value::String(word) if word == "Triggering" && number => self.amount = true,
            Value::String(word) if word.starts_with("Triggering") => self.recipient = true,
            Value::String(word) if word == "Dealer" => self.source = true,
            Value::Array(items) => items.iter().for_each(|item| self.gather(item, number)),
            Value::Object(fields) => {
                for (name, field) in fields {
                    if SCALED.contains(&name.as_str())
                        && let Some(of) = field.get("of")
                    {
                        self.gather(of, true);
                        continue;
                    }
                    self.gather(field, NUMBERS.contains(&name.as_str()));
                }
            }
            _ => {}
        }
    }
}

impl Pass<'_> {
    /// Notes `amount` of the damage at `at` as prevented by `candidate`: its steps run once the whole batch is through.
    pub(super) fn note_prevented(
        &mut self,
        at: usize,
        candidate: &Candidate,
        effects: &[Effect],
        amount: u32,
        applied: &[Origin],
    ) {
        let Item::One(Event::DamageDealt { source, target, .. }) = &self.slots[at].item else {
            return;
        };
        let (source, target) = (*source, *target);
        let reads = Reads::of(effects);
        let same = self.prevented.iter_mut().find(|earlier| {
            earlier.candidate.origin == candidate.origin
                && (earlier.target == target || !reads.recipient)
                && (earlier.source == source || (reads.amount && !reads.source))
                && earlier.effects == effects
        });
        match same {
            Some(earlier) => earlier.amount = earlier.amount.saturating_add(amount),
            None => self.prevented.push(Prevented {
                candidate: candidate.clone(),
                effects: effects.to_vec(),
                reads,
                source,
                target,
                amount,
                applied: applied.to_vec(),
            }),
        }
    }

    /// Runs the steps after the first prevention noted, reading all it prevented, and adds their events to the batch
    /// with the effects already applied; a question they ask is answered first. Steps that are declined or cannot run
    /// do nothing: the damage stays prevented.
    pub(super) fn follow_prevention(&mut self) -> Option<Decision> {
        let first = self.prevented.remove(0);
        if first.amount == 0 && first.reads.amount {
            return None;
        }
        let at = self.slots.len();
        self.slots.push(Slot {
            item: Item::One(Event::DamageDealt {
                source: first.source,
                target: first.target,
                amount: first.amount,
                deathtouch: false,
                form: crate::combat::DamageForm::Normal,
                toxic: 0,
                unpreventable: false,
            }),
            applied: first.applied.clone(),
            frozen: false,
        });
        let unit = self.unit(&self.slots[at].item);
        let ran = self.w5d_run(at, &first.candidate, &first.effects, &unit);
        self.slots.truncate(at);
        let events = match ran {
            Ran::Events(events) => events,
            Ran::Ask(decision) => return Some(decision),
            Ran::Kept => Vec::new(),
        };
        let mut events = self.w9c_fresh_tokens(events);
        events.iter_mut().for_each(clwhen_says_prevented);
        self.slots
            .extend(slots_of(events).into_iter().map(|mut slot| {
                slot.applied.clone_from(&first.applied);
                slot
            }));
        None
    }
}

#[cfg(test)]
mod tests {
    //! Goal: what the steps after a prevention read is told apart: the amount, the recipient and the source.
    use super::Reads;
    use rstest::rstest;

    #[rstest]
    #[case::life(r#"[{"GainLife":{"amount":"Triggering"}}]"#, (false, false, true))]
    #[case::counters_on_it(r#"[{"PutCounters":{"on":"Triggering","counter":"+1/+1","count":"Triggering"}}]"#, (true, false, true))]
    #[case::back_at_the_source(r#"[{"DealDamage":{"to":"Dealer","amount":"Triggering"}}]"#, (false, true, true))]
    #[case::twice_that_many(r#"[{"Mill":{"count":{"Times":{"by":2,"of":"Triggering"}}}}]"#, (false, false, true))]
    #[case::half_for_each_player(r#"[{"Draw":{"who":"Triggering","count":{"Half":{"of":"Triggering","up":false}}}}]"#, (true, false, true))]
    #[case::one_counter(r#"[{"PutCounters":{"on":"This","counter":{"Other":"incarnation"}}}]"#, (false, false, false))]
    #[case::its_controller(r#"[{"LoseLife":{"who":{"ControllerOf":"Triggering"},"amount":1}}]"#, (true, false, false))]
    fn what_the_steps_read(#[case] effects: &str, #[case] want: (bool, bool, bool)) {
        let reads = Reads::of(&serde_json::from_str::<Vec<_>>(effects).unwrap());
        assert_eq!((reads.recipient, reads.source, reads.amount), want);
    }
}
