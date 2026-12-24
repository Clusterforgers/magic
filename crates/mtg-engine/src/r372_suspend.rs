//! The haste of a creature cast through suspend (CR 702.62a): "If you cast a creature spell this way, it gains haste
//! until you lose control of the spell or the permanent it becomes." It comes from the casting, not from the card
//! having suspend, so a card that gained suspend in exile (`Effect::GainSuspend`) has it too, and it is an effect, not
//! an ability: it ends for good when its caster loses control.

use mtg_cards::keyword::Keyword;
use mtg_cards::value::CastWay;
use mtg_core::card::CardType;
use mtg_core::ids::EffectId;

use crate::effects::{ContinuousEffect, Duration, Modification, Selector as Affected};
use crate::events::Event;
use crate::object::{GameObject, ObjectRef};
use crate::state::GameState;

/// The haste the creature spell `spell`, cast for suspend and still controlled by its caster, gives the permanent it
/// becomes, the effect numbered `at` in its batch.
pub(crate) fn mp5_haste(state: &GameState, spell: &GameObject, at: u64) -> Option<Event> {
    let hasty = spell.cast_way() == Some(CastWay::Suspend)
        && spell.controller() == spell.owner()
        && spell.card().types.contains(&CardType::Creature);
    let from = spell.reference();
    let permanent = ObjectRef {
        counter: from.counter + 1,
        ..from
    };
    hasty.then(|| Event::EffectCreated {
        effect: ContinuousEffect::new(
            EffectId(state.next_effect + at),
            Affected::Objects(vec![permanent]),
            Modification::AddKeyword(Keyword::Haste),
            Duration::WhileYouControlSource,
            state.next_timestamp + at,
        )
        .from_source(permanent)
        .begun(spell.controller(), state.turn().number())
        .into(),
    })
}
