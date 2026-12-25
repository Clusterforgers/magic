//! Support records: whether the game can play a card without manual steps, computed from its
//! rules file, its imported oracle text and the primitives the engine runs. No engine is needed.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::assemble::printed_gaps;
use crate::card::{Card, ImplStatus, Span};
use crate::validate::used_primitives;

/// A face of a card as imported (the strings Scryfall gives, kept as text).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PrintedFace {
    /// Face name.
    pub name: String,
    /// Mana cost text such as `{X}{R}`; empty when the face has none.
    pub mana_cost: String,
    /// Type line such as `Legendary Creature — Beast`.
    pub type_line: String,
    /// Oracle text, lines joined by newlines.
    pub oracle_text: String,
    /// Printed power, as text (it can be `*`).
    pub power: Option<String>,
    /// Printed toughness, as text.
    pub toughness: Option<String>,
    /// Starting loyalty, as text.
    pub loyalty: Option<String>,
    /// Battle defense, as text.
    pub defense: Option<String>,
    /// The face's colors as Scryfall letters (`W`, `U`, `B`, `R`, `G`); empty when the record gives none.
    pub colors: Vec<String>,
}

/// An oracle card as imported: what the rules file is checked against.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PrintedCard {
    /// The Scryfall oracle id.
    pub oracle_id: String,
    /// The full card name.
    pub name: String,
    /// Scryfall's keyword list (it includes keyword actions and ability words).
    pub keywords: Vec<String>,
    /// Scryfall's `layout` keyword (`split`, `adventure`, `modal_dfc`, `transform`...); empty when unknown.
    pub layout: String,
    /// The faces in Scryfall's order.
    pub faces: Vec<PrintedFace>,
}

/// Whether and how well the game plays a card (`docs/deck-check.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Support {
    /// Rules exist, cover the text, the text is unchanged and the engine runs every primitive used.
    Verified,
    /// A whole draft the checker could not prove, read and found correct by a player; the game runs it like `Verified`
    /// but counts it apart (`docs/cards-dsl.md`, Read tier).
    Read,
    /// A whole translation of a Forge script that the checker could not prove but whose Oracle text equals ours: the
    /// game runs it like `Read` without a player's read and counts it apart; a `wrong` verdict ends it
    /// (`docs/cards-dsl.md`, Read tier).
    Forge,
    /// A whole draft that waits for its first read: the game runs it like `Read` (fail-soft resolution included) but
    /// shows and counts it apart, never as read; a `wrong` verdict ends it (`docs/cards-dsl.md`, Read tier).
    Unverified,
    /// Rules exist except the listed clauses.
    Partial,
    /// No rules, or the engine runs none of them: the table resolves the card by hand.
    Manual,
    /// Rules exist but the oracle text changed since they were written; counts as `Manual`.
    Stale,
    /// The engine cannot host the card.
    Unplayable,
}

impl Support {
    /// Whether the game runs every rule of the card, so nothing is played by hand: `Verified`, `Read`, `Forge` or
    /// `Unverified`.
    pub const fn runs_whole(self) -> bool {
        matches!(
            self,
            Support::Verified | Support::Read | Support::Forge | Support::Unverified
        )
    }

    /// Whether a rules file in this state gives way to a whole draft: `Partial`, `Manual` or `Stale` (which counts as
    /// `Manual`); a partial draft never outranks a rules file.
    pub const fn yields_to_whole_draft(self) -> bool {
        matches!(self, Support::Partial | Support::Manual | Support::Stale)
    }
}

/// A clause of the oracle text the game cannot run, with the reason in plain words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clause {
    /// Which face.
    pub face: usize,
    /// Where in that face's oracle text.
    pub span: Span,
    /// Why it is left to the table.
    pub reason: String,
}

/// A clause the game cannot run as the REST bodies show it: where it is and why it is left to the table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Reason {
    /// Which face the clause is in.
    pub face: usize,
    /// Where in that face's oracle text.
    pub span: Span,
    /// Why it is left to the table, in plain words.
    pub text: String,
    /// The words of the face's oracle text the span covers; empty when it covers none or the text is not known.
    #[serde(default)]
    pub quote: String,
}

impl Reason {
    /// The reason for `clause`, quoting the words it covers in `face_text`, the oracle text of its face.
    pub fn quoting(clause: &Clause, face_text: Option<&str>) -> Self {
        Reason {
            face: clause.face,
            span: clause.span,
            text: clause.reason.clone(),
            quote: face_text
                .and_then(|text| clause.span.slice(text))
                .unwrap_or_default()
                .to_owned(),
        }
    }
}

/// The support of one card and the fingerprint a deck-level hash is built from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupportRecord {
    /// The oracle id.
    pub oracle_id: String,
    /// The computed state.
    pub support: Support,
    /// The unsupported clauses (`Partial`, or the reasons behind `Manual`).
    pub clauses: Vec<Clause>,
    /// Hash of the state, clauses, implementation and both oracle fingerprints.
    pub fingerprint: String,
}

/// The primitives the running engine implements, named as [`used_primitives`] names them
/// (`Effect.DealDamage`, `Keyword.Flying`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Caps {
    everything: bool,
    names: BTreeSet<String>,
}

impl Caps {
    /// An engine that runs nothing yet.
    pub fn none() -> Caps {
        Caps::default()
    }

    /// An engine that runs every primitive (tests, and the day the last stub is filled).
    pub fn everything() -> Caps {
        Caps {
            everything: true,
            names: BTreeSet::new(),
        }
    }

    /// An engine that runs exactly these primitives.
    pub fn from_names<I, S>(names: I) -> Caps
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Caps {
            everything: false,
            names: names.into_iter().map(Into::into).collect(),
        }
    }

    /// Whether the engine runs the primitive called `name`.
    pub fn runs(&self, name: &str) -> bool {
        self.everything || self.names.contains(name)
    }

    /// The primitives of `used` the engine does not run.
    pub fn missing(&self, used: &BTreeSet<String>) -> Vec<String> {
        if self.everything {
            return Vec::new();
        }
        used.iter()
            .filter(|name| !self.names.contains(*name))
            .cloned()
            .collect()
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

pub(crate) fn digest(parts: &[&[u8]]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
        hasher.update([0]);
    }
    hex(&hasher.finalize()[..16])
}

/// Lines trimmed, whitespace collapsed and blank lines dropped, so layout changes are not errata.
fn normalized(text: &str) -> String {
    text.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The fingerprint of an oracle text: SHA-256 of the normalized text, first 16 bytes as hex.
pub fn oracle_fingerprint(text: &str) -> String {
    hex(&Sha256::digest(normalized(text).as_bytes())[..16])
}

/// The hash of a card's implementation: the compact JSON of every face's abilities, in serde's field order.
pub fn implementation_hash(card: &Card) -> String {
    let abilities: Vec<_> = card.faces.iter().map(|face| &face.abilities).collect();
    let json = serde_json::to_vec(&abilities).unwrap_or_default();
    digest(&[&json])
}

/// The hash a player's read is given on: SHA-256 (first 16 bytes as hex) over the oracle id, each face's current
/// oracle fingerprint and the implementation hash of the draft. A changed draft or an erratum gives a new hash, so the
/// verdicts on the old one count for nothing; the engine's `Caps` do not enter it.
pub fn read_hash(printed: &PrintedCard, draft: &Card) -> String {
    read_hash_of(&printed.oracle_id, &current_fingerprints(printed), draft)
}

/// The [`read_hash`] a draft has for the text it was written for, by its own face fingerprints: that of today for a current
/// draft, and still the one its verdicts were given on once the card's text changed.
pub fn written_read_hash(draft: &Card) -> String {
    let written: Vec<String> = draft
        .faces
        .iter()
        .map(|face| face.oracle_fingerprint.clone())
        .collect();
    read_hash_of(&draft.oracle_id, &written, draft)
}

/// The hash of a read of `draft` on faces with these fingerprints.
fn read_hash_of(oracle_id: &str, faces: &[String], draft: &Card) -> String {
    let implementation = read_implementation_hash(draft);
    let mut parts: Vec<&[u8]> = vec![oracle_id.as_bytes()];
    parts.extend(faces.iter().map(String::as_bytes));
    parts.push(implementation.as_bytes());
    digest(&parts)
}

/// The implementation hash a read is given on: that of the abilities without their keyword-action logs
/// (`Effect::Performed`), which change nothing a player reads, so adding one keeps the verdicts.
fn read_implementation_hash(card: &Card) -> String {
    let abilities: Vec<_> = card.faces.iter().map(|face| &face.abilities).collect();
    let json =
        String::from_utf8(serde_json::to_vec(&abilities).unwrap_or_default()).unwrap_or_default();
    digest(&[without_logs(&json).as_bytes()])
}

/// The compact JSON without each `{"Performed":...}` step and the comma that joins it to the list.
fn without_logs(json: &str) -> String {
    const LOG: &str = "{\"Performed\":";
    let mut out = String::with_capacity(json.len());
    let mut rest = json;
    while let Some(at) = rest.find(LOG) {
        let mut depth = 0_usize;
        let mut end = None;
        for (offset, c) in rest[at..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        end = Some(at + offset + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            break;
        };
        let before = &rest[..at];
        if let Some(kept) = before.strip_suffix(',') {
            out.push_str(kept);
            rest = &rest[end..];
        } else {
            out.push_str(before);
            rest = rest[end..].strip_prefix(',').unwrap_or(&rest[end..]);
        }
    }
    out.push_str(rest);
    out
}

fn current_fingerprints(printed: &PrintedCard) -> Vec<String> {
    printed
        .faces
        .iter()
        .map(|face| oracle_fingerprint(&face.oracle_text))
        .collect()
}

fn state_tag(state: Support) -> &'static str {
    match state {
        Support::Verified => "verified",
        Support::Read => "read",
        Support::Forge => "forge",
        Support::Unverified => "unverified",
        Support::Partial => "partial",
        Support::Manual => "manual",
        Support::Stale => "stale",
        Support::Unplayable => "unplayable",
    }
}

fn fingerprint(
    oracle_id: &str,
    state: Support,
    clauses: &[Clause],
    card: Option<&Card>,
    current: &[String],
) -> String {
    let mut parts: Vec<String> = vec![oracle_id.to_owned(), state_tag(state).to_owned()];
    parts.extend(
        clauses
            .iter()
            .map(|c| format!("{}:{}:{}:{}", c.face, c.span.start, c.span.end, c.reason)),
    );
    if let Some(card) = card {
        parts.push(implementation_hash(card));
        parts.extend(card.faces.iter().map(|f| f.oracle_fingerprint.clone()));
    }
    parts.extend(current.iter().cloned());
    let slices: Vec<&[u8]> = parts.iter().map(String::as_bytes).collect();
    digest(&slices)
}

pub(crate) fn whole_text(text: &str) -> Span {
    Span {
        start: 0,
        end: u32::try_from(text.chars().count()).unwrap_or(u32::MAX),
    }
}

/// The clauses and state of a card whose text is unchanged: declared clauses plus what the engine lacks.
fn gate(card: &Card, printed: &PrintedCard, caps: &Caps) -> (Support, Vec<Clause>) {
    let mut clauses = Vec::new();
    let mut covered = 0usize;
    for (index, face) in card.faces.iter().enumerate() {
        let mut gaps = BTreeSet::new();
        for ability in &face.abilities {
            if let crate::ability::Ability::Manual { reason, span } = ability {
                clauses.push(Clause {
                    face: index,
                    span: *span,
                    reason: reason.clone(),
                });
                continue;
            }
            let missing = caps.missing(&used_primitives(ability));
            if missing.is_empty() {
                covered += 1;
            }
            gaps.extend(missing);
        }
        if !gaps.is_empty() {
            let text = printed
                .faces
                .get(index)
                .map_or("", |f| f.oracle_text.as_str());
            clauses.push(Clause {
                face: index,
                span: whole_text(text),
                reason: format!(
                    "you apply this by hand; the game does not run yet: {}",
                    gaps.iter()
                        .map(|name| plain_name(name))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            });
        }
    }
    let state = if clauses.is_empty() {
        Support::Verified
    } else if covered == 0 {
        Support::Manual
    } else {
        Support::Partial
    };
    (state, clauses)
}

/// A primitive's name in words a player reads: `Effect.DealDamage` is "deal damage".
fn plain_name(name: &str) -> String {
    let leaf = name.rsplit('.').next().unwrap_or(name);
    let chars: Vec<char> = leaf.chars().collect();
    let mut words = String::new();
    for (at, &ch) in chars.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|i| chars.get(i));
        let after = chars.get(at + 1);
        let starts_word = ch.is_uppercase()
            && before.is_some_and(|b| !b.is_uppercase() || after.is_some_and(|a| a.is_lowercase()));
        if starts_word {
            words.push(' ');
        }
        words.extend(ch.to_lowercase());
    }
    words
}

/// Whether `text` says anything outside parentheses.
///
/// Reminder text in parentheses explains a rule and adds none. A parenthesis that never closes counts
/// as text, since nothing then shows that the rest is only a reminder.
pub fn has_rules_text(text: &str) -> bool {
    let mut depth = 0usize;
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            c if depth == 0 && !c.is_whitespace() => return true,
            _ => {}
        }
    }
    depth > 0
}

/// A card without a rules file: one with no rules text on any face plays as printed, any other is left to the table.
fn unfiled(printed: &PrintedCard, caps: &Caps) -> (Support, Vec<Clause>) {
    let vanilla = !printed.faces.is_empty()
        && printed
            .faces
            .iter()
            .all(|face| !has_rules_text(&face.oracle_text));
    if !vanilla {
        return (Support::Manual, Vec::new());
    }
    let gaps = printed_gaps(printed, caps);
    if gaps.is_empty() {
        (Support::Verified, Vec::new())
    } else {
        (Support::Manual, gaps)
    }
}

/// The support of one card: a pure function of its rules file (if any), its imported text and the engine's capabilities.
pub fn support(card: Option<&Card>, printed: &PrintedCard, caps: &Caps) -> SupportRecord {
    let current = current_fingerprints(printed);
    let (state, clauses) = match card.map(|c| (c, c.impl_status)) {
        None => unfiled(printed, caps),
        Some((_, ImplStatus::Manual)) => (Support::Manual, Vec::new()),
        Some((_, ImplStatus::Unplayable)) => (Support::Unplayable, Vec::new()),
        Some((card, ImplStatus::Full | ImplStatus::Partial)) => {
            let drifted = card.faces.len() != printed.faces.len()
                || card.faces.iter().zip(&printed.faces).zip(&current).any(
                    |((rules, face), now)| {
                        rules.name != face.name || rules.oracle_fingerprint != *now
                    },
                );
            let gaps = printed_gaps(printed, caps);
            if drifted {
                (Support::Stale, Vec::new())
            } else if !gaps.is_empty() {
                // Characteristics the engine cannot hold are no ground for trusting the rules.
                (Support::Manual, gaps)
            } else {
                gate(card, printed, caps)
            }
        }
    };
    SupportRecord {
        oracle_id: printed.oracle_id.clone(),
        fingerprint: fingerprint(&printed.oracle_id, state, &clauses, card, &current),
        support: state,
        clauses,
    }
}

/// Why a card that its deck's owner marked "play by hand" is left to the table.
pub const OWNER_BY_HAND: &str = "the deck's owner chose to play it by hand";

/// The `Manual` record of a card its deck's owner plays by hand, whatever `record` (the card's own support) says: one
/// clause of no span with [`OWNER_BY_HAND`], and a fingerprint apart from that of the card's own record. A card the
/// engine cannot host (`Unplayable`) stays as it is.
pub fn by_owner_hand(record: &SupportRecord) -> SupportRecord {
    if record.support == Support::Unplayable {
        return record.clone();
    }
    let clauses = vec![Clause {
        face: 0,
        span: Span { start: 0, end: 0 },
        reason: OWNER_BY_HAND.to_owned(),
    }];
    let parts = [
        record.oracle_id.as_bytes(),
        b"by-hand".as_slice(),
        record.fingerprint.as_bytes(),
    ];
    SupportRecord {
        oracle_id: record.oracle_id.clone(),
        support: Support::Manual,
        clauses,
        fingerprint: digest(&parts),
    }
}

/// The name of the reason a card plays by hand when its rules read back as other text than the card.
pub const READBACK_DIFFERS: &str = "readback:Differs";

/// The `Manual` record of rules that read back as other text than the card (`differs`, the clauses
/// [`crate::proposal::differing`] finds): rules that may play wrong never play automatically, and each such clause
/// names the reason.
pub fn held_back(
    printed: &PrintedCard,
    card: Option<&Card>,
    differs: &[crate::proposal::ClauseReport],
) -> SupportRecord {
    let clauses: Vec<Clause> = differs
        .iter()
        .map(|clause| Clause {
            face: clause.face,
            span: clause.span,
            reason: match &clause.state {
                crate::proposal::ClauseState::Differs { written, .. } => format!(
                    "{READBACK_DIFFERS}: the rules read back as \u{201c}{written}\u{201d}, not as the card's text"
                ),
                _ => format!("{READBACK_DIFFERS}: the rules read back as other text than the card"),
            },
        })
        .collect();
    let current = current_fingerprints(printed);
    SupportRecord {
        oracle_id: printed.oracle_id.clone(),
        fingerprint: fingerprint(
            &printed.oracle_id,
            Support::Manual,
            &clauses,
            card,
            &current,
        ),
        support: Support::Manual,
        clauses,
    }
}

/// The `Read` record of a draft the engine can run whole: what `Verified` would be for it, as `Read`. `None` while the
/// draft is not whole, its text drifted, or the engine lacks a primitive it uses; whether a player approved it is the
/// caller's question.
pub(crate) fn read_support(
    draft: &Card,
    printed: &PrintedCard,
    caps: &Caps,
    tier: Support,
) -> Option<SupportRecord> {
    if draft.impl_status != ImplStatus::Full {
        return None;
    }
    let proven = support(Some(draft), printed, caps);
    (proven.support == Support::Verified).then(|| SupportRecord {
        fingerprint: fingerprint(
            &printed.oracle_id,
            tier,
            &proven.clauses,
            Some(draft),
            &current_fingerprints(printed),
        ),
        support: tier,
        ..proven
    })
}

/// The `Unverified` record of a whole rules file or draft written for another text of the card (`Stale`): its rules go on
/// playing automatically, shown as not checked, until they are written for the current text. `None` while the file is not
/// whole, its faces are not the card's by name, or the engine lacks a primitive it uses or a printed characteristic.
pub fn drifted_support(card: &Card, printed: &PrintedCard, caps: &Caps) -> Option<SupportRecord> {
    let same_faces = card.faces.len() == printed.faces.len()
        && card
            .faces
            .iter()
            .zip(&printed.faces)
            .all(|(rules, face)| rules.name == face.name);
    if card.impl_status != ImplStatus::Full
        || !same_faces
        || !printed_gaps(printed, caps).is_empty()
    {
        return None;
    }
    let (state, clauses) = gate(card, printed, caps);
    (state == Support::Verified).then(|| SupportRecord {
        oracle_id: printed.oracle_id.clone(),
        fingerprint: fingerprint(
            &printed.oracle_id,
            Support::Unverified,
            &clauses,
            Some(card),
            &current_fingerprints(printed),
        ),
        support: Support::Unverified,
        clauses,
    })
}

/// The `Partial` record of a proved partial draft: its lines left by hand are the `Manual` abilities, and the engine must
/// run every other one, so no line turns by hand behind the proof. `None` while the draft is not `partial`, its text
/// drifted, or a primitive of an automatic line is missing from `caps`.
pub(crate) fn partial_support(
    draft: &Card,
    printed: &PrintedCard,
    caps: &Caps,
) -> Option<SupportRecord> {
    if draft.impl_status != ImplStatus::Partial {
        return None;
    }
    let runs = draft
        .abilities()
        .filter(|(_, ability)| !ability.is_manual())
        .all(|(_, ability)| caps.missing(&used_primitives(ability)).is_empty());
    let record = support(Some(draft), printed, caps);
    (runs && record.support == Support::Partial).then_some(record)
}

#[cfg(test)]
mod tests {
    //! Goal: fingerprints ignore layout but not wording, and the support state follows the declared status, the oracle text and what the engine runs.
    use super::*;
    use rstest::rstest;

    use crate::ability::Ability;
    use crate::card::Face;
    use crate::effect::Effect;
    use crate::keyword::Keyword;
    use crate::refs::{Ref, TargetSpec, Targetable};
    use crate::value::Amount;

    const TEXT: &str = "Lightning Bolt deals 3 damage to any target.";

    fn bolt_ability() -> Ability {
        Ability::Spell {
            targets: vec![TargetSpec {
                what: Targetable::AnyTarget,
                bounds: crate::refs::Bounds::default(),
                divide: None,
            }],
            effects: vec![Effect::DealDamage {
                excess: None,
                unpreventable: false,
                source: None,
                to: Ref::Target(0),
                amount: Amount::Fixed(3),
            }],
        }
    }

    fn card(status: ImplStatus, abilities: Vec<Ability>, text: &str) -> Card {
        Card {
            oracle_id: "4457ed35-7c10-48c8-9776-456485fdf070".into(),
            name: "Lightning Bolt".into(),
            impl_status: status,
            faces: vec![Face {
                name: "Lightning Bolt".into(),
                oracle_fingerprint: oracle_fingerprint(text),
                abilities,
            }],
            notes: None,
        }
    }

    fn printed(text: &str) -> PrintedCard {
        PrintedCard {
            layout: String::new(),
            oracle_id: "4457ed35-7c10-48c8-9776-456485fdf070".into(),
            name: "Lightning Bolt".into(),
            keywords: vec![],
            faces: vec![PrintedFace {
                name: "Lightning Bolt".into(),
                oracle_text: text.into(),
                ..PrintedFace::default()
            }],
        }
    }

    const CLUE: &str = r#"{"CreateToken":{"token":{"Named":"clue"}}}"#;
    const LOG: &str =
        r#"{"Performed":{"action":"Investigated","times":{"Count":[{"Type":"Creature"}]}}}"#;

    /// A spell of these steps, each a JSON effect.
    fn spell(steps: &[&str]) -> Ability {
        serde_json::from_str(&format!(
            r#"{{"Spell":{{"effects":[{}]}}}}"#,
            steps.join(",")
        ))
        .unwrap()
    }

    #[rstest]
    #[case::log_after(&[CLUE, LOG], &[CLUE], true)]
    #[case::log_first(&[LOG, CLUE], &[CLUE], true)]
    #[case::two_logs(&[CLUE, LOG, CLUE, LOG], &[CLUE, CLUE], true)]
    #[case::nested(
        &[r#"{"May":{"effects":[{"CreateToken":{"token":{"Named":"clue"}}},{"Performed":{"action":"Investigated"}}]}}"#],
        &[r#"{"May":{"effects":[{"CreateToken":{"token":{"Named":"clue"}}}]}}"#],
        true
    )]
    #[case::another_step(&[CLUE, CLUE], &[CLUE], false)]
    fn a_read_ignores_the_keyword_action_logs(
        #[case] with: &[&str],
        #[case] without: &[&str],
        #[case] same: bool,
    ) {
        let logged = card(ImplStatus::Full, vec![spell(with)], TEXT);
        let plain = card(ImplStatus::Full, vec![spell(without)], TEXT);
        let printed = printed(TEXT);
        assert_eq!(
            read_hash(&printed, &logged) == read_hash(&printed, &plain),
            same
        );
        // Without a log the read hash is the one it always was: over the implementation hash.
        let before = digest(&[
            printed.oracle_id.as_bytes(),
            oracle_fingerprint(TEXT).as_bytes(),
            implementation_hash(&plain).as_bytes(),
        ]);
        assert_eq!(read_hash(&printed, &plain), before);
    }

    #[rstest]
    #[case::same("a b\nc", "a b\nc", true)]
    #[case::spacing("a   b \n c", "a b\nc", true)]
    #[case::blank_lines("a b\n\nc\n", "a b\nc", true)]
    #[case::wording("a b\nc", "a c\nb", false)]
    #[case::case("Draw", "draw", false)]
    fn fingerprints_ignore_layout_only(
        #[case] left: &str,
        #[case] right: &str,
        #[case] equal: bool,
    ) {
        assert_eq!(oracle_fingerprint(left) == oracle_fingerprint(right), equal);
        assert_eq!(oracle_fingerprint(left).len(), 32);
    }

    #[rstest]
    #[case::verified(Support::Verified, true)]
    #[case::read(Support::Read, true)]
    #[case::partial(Support::Partial, false)]
    #[case::manual(Support::Manual, false)]
    #[case::stale(Support::Stale, false)]
    #[case::unplayable(Support::Unplayable, false)]
    fn only_verified_and_read_cards_run_whole(#[case] state: Support, #[case] whole: bool) {
        assert_eq!(state.runs_whole(), whole);
    }

    #[rstest]
    #[case::the_engine_runs_it(Caps::everything(), Some(Support::Read))]
    #[case::the_engine_lacks_a_primitive(Caps::none(), None)]
    fn a_read_record_is_what_a_verified_one_would_be(
        #[case] caps: Caps,
        #[case] expected: Option<Support>,
    ) {
        let rules = card(ImplStatus::Full, vec![bolt_ability()], TEXT);
        let record = read_support(&rules, &printed(TEXT), &caps, Support::Read);
        assert_eq!(record.as_ref().map(|r| r.support), expected);
        if let Some(record) = record {
            let verified = support(Some(&rules), &printed(TEXT), &caps);
            assert_eq!(verified.support, Support::Verified);
            assert_eq!(record.clauses, vec![]);
            assert_ne!(record.fingerprint, verified.fingerprint);
        }
    }

    #[rstest]
    #[case::partial(ImplStatus::Partial)]
    #[case::manual(ImplStatus::Manual)]
    fn only_a_full_draft_has_a_read_record(#[case] status: ImplStatus) {
        let rules = card(status, vec![bolt_ability()], TEXT);
        assert_eq!(
            read_support(&rules, &printed(TEXT), &Caps::everything(), Support::Read),
            None
        );
    }

    #[test]
    fn the_fingerprint_of_nothing_is_the_hash_of_the_empty_string() {
        assert_eq!(oracle_fingerprint(""), "e3b0c44298fc1c149afbf4c8996fb924");
    }

    #[rstest]
    #[case::runs(Caps::everything(), Support::Verified)]
    #[case::engine_has_nothing(Caps::none(), Support::Manual)]
    #[case::engine_has_it(Caps::from_names(["Ability.Spell", "Effect.DealDamage"]), Support::Verified)]
    fn the_engine_decides_between_verified_and_manual(
        #[case] caps: Caps,
        #[case] expected: Support,
    ) {
        let record = support(
            Some(&card(ImplStatus::Full, vec![bolt_ability()], TEXT)),
            &printed(TEXT),
            &caps,
        );
        assert_eq!(record.support, expected);
        assert_eq!(record.clauses.is_empty(), expected == Support::Verified);
    }

    #[test]
    fn a_gap_in_the_engine_is_a_clause_over_the_face_text() {
        let record = support(
            Some(&card(
                ImplStatus::Full,
                vec![bolt_ability(), Ability::Keyword(Keyword::Flying)],
                TEXT,
            )),
            &printed(TEXT),
            &Caps::from_names(["Keyword.Flying"]),
        );
        assert_eq!(record.support, Support::Partial);
        assert_eq!(record.clauses.len(), 1);
        assert_eq!(record.clauses[0].span, Span { start: 0, end: 44 });
        assert!(
            record.clauses[0].reason.ends_with("deal damage"),
            "{:?}",
            record.clauses
        );
    }

    #[test]
    fn changed_text_makes_the_card_stale_and_changes_its_fingerprint() {
        let rules = card(ImplStatus::Full, vec![bolt_ability()], TEXT);
        let before = support(Some(&rules), &printed(TEXT), &Caps::everything());
        let after = support(
            Some(&rules),
            &printed("Lightning Bolt deals 4 damage to any target."),
            &Caps::everything(),
        );
        assert_eq!(after.support, Support::Stale);
        assert_ne!(before.fingerprint, after.fingerprint);
    }

    #[rstest]
    #[case::no_file(None, Support::Manual)]
    #[case::manual(Some(ImplStatus::Manual), Support::Manual)]
    #[case::unplayable(Some(ImplStatus::Unplayable), Support::Unplayable)]
    fn cards_without_rules_are_manual_and_declared_unplayable_stays(
        #[case] status: Option<ImplStatus>,
        #[case] expected: Support,
    ) {
        let rules = status.map(|s| card(s, vec![], TEXT));
        let record = support(rules.as_ref(), &printed(TEXT), &Caps::everything());
        assert_eq!(record.support, expected);
    }

    #[test]
    fn declared_clauses_make_a_partial_card_and_keep_their_spans() {
        let clause = Ability::Manual {
            reason: "no effect for this yet".into(),
            span: Span { start: 5, end: 12 },
        };
        let record = support(
            Some(&card(
                ImplStatus::Partial,
                vec![Ability::Keyword(Keyword::Flying), clause],
                TEXT,
            )),
            &printed(TEXT),
            &Caps::everything(),
        );
        assert_eq!(record.support, Support::Partial);
        assert_eq!(record.clauses[0].span, Span { start: 5, end: 12 });
    }

    #[test]
    fn the_fingerprint_follows_the_data_the_state_and_the_text() {
        let a = card(ImplStatus::Full, vec![bolt_ability()], TEXT);
        let mut b = a.clone();
        b.faces[0].abilities = vec![Ability::Keyword(Keyword::Flying)];
        let p = printed(TEXT);
        let caps = Caps::everything();
        let fa = support(Some(&a), &p, &caps).fingerprint;
        assert_eq!(fa, support(Some(&a), &p, &caps).fingerprint);
        assert_ne!(fa, support(Some(&b), &p, &caps).fingerprint);
        assert_ne!(fa, support(Some(&a), &p, &Caps::none()).fingerprint);
        assert_ne!(fa, support(None, &p, &caps).fingerprint);
    }

    #[rstest]
    #[case::nothing("", false)]
    #[case::blanks("  \n\t ", false)]
    #[case::reminder("({T}: Add {G}.)", false)]
    #[case::reminder_lines("(One.)\n(Two.)", false)]
    #[case::nested("(Outer (inner) reminder.)", false)]
    #[case::keyword("Flying", true)]
    #[case::keyword_with_reminder("Flying (This creature can't be blocked.)", true)]
    #[case::text_after_reminder("({T}: Add {C}.) {T}: Add {C}.", true)]
    #[case::text_without_reminder("{T}: Add {C}.", true)]
    #[case::never_closed("(Add {G}.", true)]
    #[case::stray_close(") Add {G}.", true)]
    fn only_text_outside_parentheses_is_rules_text(#[case] text: &str, #[case] expected: bool) {
        assert_eq!(has_rules_text(text), expected);
    }

    fn vanilla(text: &str) -> PrintedCard {
        let mut shown = printed(text);
        shown.faces[0].type_line = "Creature \u{2014} Bear".into();
        shown.faces[0].power = Some("2".into());
        shown.faces[0].toughness = Some("2".into());
        shown
    }

    #[rstest]
    #[case::vanilla_creature("", Support::Verified)]
    #[case::basic_land("({T}: Add {G}.)", Support::Verified)]
    #[case::reminder_lines("(One.)\n(Two.)", Support::Verified)]
    #[case::keyword("Flying", Support::Manual)]
    #[case::keyword_with_reminder("Flying (Reminder.)", Support::Manual)]
    #[case::wastes("{T}: Add {C}.", Support::Manual)]
    #[case::spell(TEXT, Support::Manual)]
    #[case::never_closed("(Reminder", Support::Manual)]
    fn a_card_without_a_file_is_verified_only_when_it_has_no_rules_text(
        #[case] text: &str,
        #[case] expected: Support,
        #[values(Caps::none(), Caps::everything())] caps: Caps,
    ) {
        let record = support(None, &vanilla(text), &caps);
        assert_eq!(record.support, expected);
        assert!(
            record.clauses.is_empty(),
            "nothing is left to the table: {:?}",
            record.clauses
        );
    }

    #[test]
    fn a_card_printed_beyond_the_engine_stays_manual_until_the_engine_catches_up() {
        let mut star = vanilla("");
        star.faces[0].power = Some("*".into());
        let record = support(None, &star, &Caps::none());
        assert_eq!(record.support, Support::Manual);
        assert_eq!(record.clauses.len(), 1, "{:?}", record.clauses);
        assert!(record.clauses[0].reason.contains("power"));
        let lifted = Caps::from_names([crate::assemble::VARIABLE_STATS]);
        assert_eq!(support(None, &star, &lifted).support, Support::Verified);

        let mut two_faced = vanilla("");
        two_faced.faces.push(PrintedFace {
            name: "Back".into(),
            type_line: "Creature \u{2014} Bear".into(),
            ..PrintedFace::default()
        });
        let record = support(None, &two_faced, &Caps::none());
        assert_eq!((record.support, record.clauses.len()), (Support::Manual, 1));
        let lifted = Caps::from_names([crate::assemble::FACES]);
        assert_eq!(
            support(None, &two_faced, &lifted).support,
            Support::Manual,
            "a card with no layout the engine plays stays out"
        );
        two_faced.layout = "modal_dfc".into();
        assert_eq!(
            support(None, &two_faced, &lifted).support,
            Support::Verified
        );
    }

    #[test]
    fn a_record_without_faces_has_no_text_to_vouch_for() {
        let bare = PrintedCard::default();
        assert_eq!(
            support(None, &bare, &Caps::everything()).support,
            Support::Manual
        );
    }

    #[test]
    fn a_declared_manual_card_stays_manual_even_when_its_text_is_empty() {
        let rules = card(ImplStatus::Manual, vec![], "");
        let record = support(Some(&rules), &vanilla(""), &Caps::everything());
        assert_eq!(record.support, Support::Manual);
    }

    mod generated {
        //! Goal: over generated texts, a text is rules text exactly when something stands outside every balanced pair of parentheses.
        use super::*;
        use proptest::prelude::*;

        /// A piece of text and whether it says anything on its own.
        fn piece() -> impl Strategy<Value = (String, bool)> {
            prop_oneof![
                prop::sample::select(vec![" ", "\n", "\t"]).prop_map(|s| (s.to_owned(), false)),
                "[A-Za-z{}:. ]{0,12}".prop_map(|inner| (format!("({inner})"), false)),
                "[A-Za-z]{1,6}".prop_map(|word| (word, true)),
            ]
        }

        proptest! {
            #[test]
            fn text_is_rules_text_exactly_when_a_piece_outside_reminders_says_something(
                pieces in prop::collection::vec(piece(), 0..8)
            ) {
                let text: String = pieces.iter().map(|(text, _)| text.as_str()).collect();
                let expected = pieces.iter().any(|(_, says)| *says);
                prop_assert_eq!(has_rules_text(&text), expected, "{:?}", text);
            }
        }
    }
}
