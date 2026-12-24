//! rk4: "All creatures can't attack this turn." is printed "Creatures can't attack this turn." (checker only).

/// Adds the wordings with "creatures" for "all creatures" before "can't".
pub(super) fn add(texts: &mut Vec<String>) {
    let found: Vec<String> = texts
        .iter()
        .filter(|text| text.contains("ll creatures can't "))
        .flat_map(|text| {
            [
                ("All creatures can't ", "Creatures can't "),
                ("all creatures can't ", "creatures can't "),
            ]
            .map(|(all, print)| text.replace(all, print))
        })
        .filter(|text| !texts.contains(text))
        .collect();
    texts.extend(found);
}
