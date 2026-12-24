//! gn1jf riders a writer must not drop: a destruction that can't be regenerated says "regenerated" and damage that
//! can't be prevented says "can't be prevented", so a wording without the rider never reads back as the data.

use crate::ability::Ability;
use crate::compile::read::ability_json::text_of;

/// The riders: the words of the data and the words its wording must have.
const GN1JF_RIDERS: [(&str, &str); 2] = [
    ("\"regenerate\":false", "regenerated"),
    ("\"unpreventable\":true", "prevented"),
];

/// Keeps only the wordings that say each rider the ability has.
pub(super) fn gn1jf_keep_riders(ability: &Ability, texts: &mut Vec<String>) {
    if texts.is_empty() {
        return;
    }
    let Some(data) = text_of(ability) else {
        return;
    };
    for (rider, words) in GN1JF_RIDERS {
        if data.contains(rider) {
            texts.retain(|text| text.contains(words));
        }
    }
}
