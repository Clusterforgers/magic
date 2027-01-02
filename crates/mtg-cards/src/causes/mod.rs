//! Every fault found once by a reader, as a check over all cards: the words of a face held against its rules
//! (`words`, `vocabulary`), when and how often its abilities work (`timing`), and the shapes of rules that are wrong
//! whatever the card says (`shape`) or that reach another number of things than it says (`reach`).

mod exceptions;
mod facts;
mod putters;
mod reach;
mod shape;
mod text;
mod timing;
mod vocabulary;
mod words;

#[cfg(test)]
mod tests;

use crate::card::{Face, ImplStatus};
use crate::support::PrintedFace;
use facts::Facts;
use text::Text;

/// What the checks of the known causes find in a face, each with the words or the rules it is about.
pub fn check_face(status: ImplStatus, face: &Face, shown: &PrintedFace) -> Vec<String> {
    if status != ImplStatus::Full || face.abilities.is_empty() {
        return Vec::new();
    }
    let mut found = every_finding(face, shown);
    found.retain(|finding| !exceptions::excused(&face.name, finding));
    found
}

/// The findings, the excused ones too.
fn every_finding(face: &Face, shown: &PrintedFace) -> Vec<String> {
    // The rules parsed, so they are written again.
    let Ok(rules) = serde_json::to_value(&face.abilities) else {
        return Vec::new();
    };
    let facts = Facts::of(&rules);
    let text = Text::of(shown);
    let mut found = words::check(&text, &facts);
    vocabulary::check(&text, &facts, &mut found);
    putters::check(&text, &facts, &mut found);
    shape::check(&text, &rules, &mut found);
    reach::check(&text, &rules, &mut found);
    timing::check(&text, &rules, &mut found);
    found
}
