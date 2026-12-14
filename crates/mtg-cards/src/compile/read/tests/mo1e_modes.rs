//! Goal: a mode's one effect that no other writer words reads back as the mode prints it, and a near miss does not.
use super::*;

const CANT_GAIN: &str = r#"{"Spell":{"effects":[{"Rule":{"rule":{"CantGainLife":"Opponents"},"duration":"UntilEndOfTurn"}}]}}"#;
const OWN: &str = r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"OwnedBy":"You"}]},"mods":[{"SetController":"You"}],"duration":"Forever"}}]}}"#;
const SHUFFLE: &str = r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Move":{"what":{"Each":[{"In":"Graveyard"},{"OwnedBy":{"Target":0}}]},"to":{"Library":{"place":"Shuffled"}}}}]}}"#;
const AURA: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Subtype":"Aura"},{"AttachedTo":{"Each":[{"Type":"Creature"}]}}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#;

#[rstest]
#[case::cant_gain(CANT_GAIN, "Your opponents can't gain life this turn.", true)]
#[case::cant_gain_players(CANT_GAIN, "Players can't gain life this turn.", false)]
#[case::cant_gain_forever(r#"{"Spell":{"effects":[{"Rule":{"rule":{"CantGainLife":"Opponents"},"duration":"Forever"}}]}}"#, "Your opponents can't gain life this turn.", false)]
#[case::own(OWN, "Gain control of all permanents you own.", true)]
#[case::own_until_end_of_turn(r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"OwnedBy":"You"}]},"mods":[{"SetController":"You"}],"duration":"UntilEndOfTurn"}}]}}"#, "Gain control of all permanents you own.", false)]
#[case::shuffle(
    SHUFFLE,
    "Target player shuffles their graveyard into their library.",
    true
)]
#[case::shuffle_to_top(r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Move":{"what":{"Each":[{"In":"Graveyard"},{"OwnedBy":{"Target":0}}]},"to":{"Library":{"place":"Top"}}}}]}}"#, "Target player shuffles their graveyard into their library.", false)]
#[case::aura(AURA, "Destroy target Aura attached to a creature.", true)]
#[case::aura_anywhere(r#"{"Spell":{"targets":[{"what":{"Object":[{"Subtype":"Aura"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#, "Destroy target Aura attached to a creature.", false)]
fn a_mode_effect_reads_back(#[case] json: &str, #[case] clause: &str, #[case] expected: bool) {
    let texts = written_variants(&ability(json));
    assert_eq!(
        texts.iter().any(|text| same_text(text, clause)),
        expected,
        "{texts:?}"
    );
}
