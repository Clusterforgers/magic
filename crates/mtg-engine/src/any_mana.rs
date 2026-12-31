//! "Mana of any type can be spent to cast that spell" (CR 609.4b): it says which mana pays and leaves the cost as it is. So
//! the total is worked out as printed first, and a reduction takes away no more than the generic mana; only then does any
//! mana pay a colored symbol. While something helps pay (delve, improvise and assist pay generic mana alone, CR 702.66a,
//! 702.126a, 702.132a) the symbols stay and the payment carries what pays them.

use std::borrow::Cow;

use mtg_cards::modify::SpendAs;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use crate::spend::Spend;
use crate::state::GameState;

/// How the mana of one cast is spent.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AnyMana {
    spend_as: SpendAs,
    helped: bool,
}

/// The wider of two permissions: any type over any color over the rest.
fn wider(one: SpendAs, other: SpendAs) -> SpendAs {
    [SpendAs::AnyType, SpendAs::AnyColor]
        .into_iter()
        .find(|wide| one == *wide || other == *wide)
        .unwrap_or(one)
}

impl AnyMana {
    /// How `player` may spend mana on `spell` where it is now: by the rules in force, by the permission it is cast
    /// through and by what the resolution that has it cast says (`granted`); `helped` when something may help pay.
    pub(crate) fn of(
        state: &GameState,
        player: PlayerId,
        spell: ObjectId,
        granted: SpendAs,
        helped: bool,
    ) -> Self {
        let mut spend_as = wider(
            granted,
            crate::rules::ep24_spend_as(state, player, Some(spell), None),
        );
        if spend_as != SpendAs::AnyType
            && let Some(card) = state.object(spell)
        {
            for wide in [SpendAs::AnyType, SpendAs::AnyColor] {
                if crate::rules::permission_spends_as(state, player, card, wide) {
                    spend_as = wider(spend_as, wide);
                    break;
                }
            }
        }
        let wide = matches!(spend_as, SpendAs::AnyType | SpendAs::AnyColor);
        let helped = helped || wide && crate::announce::assist::has_assist(state, player, spell);
        AnyMana { spend_as, helped }
    }

    /// The total cost `total` as mana has to cover it.
    pub(crate) fn cost(self, total: &ManaCost) -> Cow<'_, ManaCost> {
        match self.spend_as {
            _ if self.helped => Cow::Borrowed(total),
            SpendAs::AnyType => Cow::Owned(total.paid_by_any_mana()),
            SpendAs::AnyColor => Cow::Owned(total.paid_by_any_color()),
            SpendAs::Normal | SpendAs::ColorlessAsAnyColor | SpendAs::SnowAsAnyColor => {
                Cow::Borrowed(total)
            }
        }
    }

    /// The payment `spend` with what pays each symbol that [`AnyMana::cost`] left.
    pub(crate) fn spend(self, mut spend: Spend) -> Spend {
        if self.helped && matches!(self.spend_as, SpendAs::AnyType | SpendAs::AnyColor) {
            spend.r111_pays = Some(crate::r111_spend_as::any_mana_pays(
                spend.r111_pays,
                self.spend_as == SpendAs::AnyType,
            ));
        }
        spend
    }
}
