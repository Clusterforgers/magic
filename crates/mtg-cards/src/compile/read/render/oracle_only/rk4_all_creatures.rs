//! rk4: "All creatures can't attack this turn." is printed "Creatures can't attack this turn." (checker only).
use crate::compile::read::distinct::Distinct as _;

/// Adds the wordings with "creatures" for "all creatures" before "can't".
pub(super) fn add(texts: &mut Vec<String>) {
    let found: Vec<String> = texts
        .iter()
        .flat_map(|text| {
            [
                ("All creatures can't ", "Creatures can't "),
                ("all creatures can't ", "creatures can't "),
            ]
            .into_iter()
            .filter(|(all, _)| text.contains(all))
            .map(|(all, print)| text.replace(all, print))
        })
        .collect();
    let found = texts.absent(found);
    texts.extend(found);
}
