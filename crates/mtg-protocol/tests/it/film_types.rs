//! Goal: films outlive the types they were written in: every member of a type a stored step or head is made of is on record in `tests/fixtures/films/types.txt`, so a type that gains, loses or changes one fails here until there is a new film format or a written reason why older pages still read (what an older page simply leaves out is given its reason by `MTG_UPDATE_FILM_TYPES=1`); the record itself tells such an addition from every other change.
#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use mtg_protocol::film::FILM_FORMAT;
use rstest::rstest;

use crate::common::generated;

/// What a stored page and head are made of.
const ROOTS: [&str; 4] = ["EventBatch", "ReplayTurn", "ReplayLife", "ReplayMoment"];

/// Where a reason has yet to be written.
const OPEN: &str = "?";

/// `text` cut at every `mark` that is not inside brackets or quotes.
fn split(text: &str, mark: char) -> Vec<&str> {
    let (mut depth, mut quoted, mut from) = (0_i32, false, 0);
    let mut parts = Vec::new();
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            c if c == mark && depth == 0 => {
                parts.push(&text[from..at]);
                from = at + c.len_utf8();
            }
            '{' | '[' | '<' | '(' => depth += 1,
            '}' | ']' | '>' | ')' => depth -= 1,
            _ => {}
        }
    }
    parts.push(&text[from..]);
    parts
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

fn unquoted(text: &str) -> Option<&str> {
    let name = text.strip_prefix('"')?.strip_suffix('"')?;
    (!name.contains('"')).then_some(name)
}

/// The fields of an object type, each with its type; none for any other type.
fn fields(ty: &str) -> Option<Vec<(&str, &str)>> {
    let inside = ty.strip_prefix('{')?.strip_suffix('}')?;
    split(inside, ',')
        .into_iter()
        .map(|field| {
            let (name, ty) = field.split_once(':')?;
            // A map's key stands in brackets and is no field.
            let name = name.trim();
            (!name.starts_with('[')).then(|| (unquoted(name).unwrap_or(name), ty.trim()))
        })
        .collect()
}

/// One line for every member of `ty` at `path`: a variant follows a `|`, a field a `.`.
fn members(path: &str, ty: &str, lines: &mut BTreeSet<String>) {
    let parts = split(ty, '|');
    let is_variant = |part: &&str| {
        unquoted(part).is_some()
            || fields(part).is_some_and(|fields| {
                fields.len() == 1 || fields.first().is_some_and(|(_, ty)| unquoted(ty).is_some())
            })
    };
    if parts.len() > 1 && parts.iter().any(is_variant) {
        for part in parts {
            variant(path, part, lines);
        }
    } else if let Some(fields) = fields(ty) {
        lines.insert(path.to_owned());
        for (name, ty) in fields {
            members(&format!("{path}.{name}"), ty, lines);
        }
    } else {
        lines.insert(format!("{path}: {ty}"));
    }
}

fn variant(path: &str, part: &str, lines: &mut BTreeSet<String>) {
    if let Some(name) = unquoted(part) {
        lines.insert(format!("{path}|{name}"));
        return;
    }
    match fields(part).as_deref() {
        Some([(tag, name), rest @ ..]) if unquoted(name).is_some() => {
            let path = format!("{path}|{}", unquoted(name).unwrap());
            lines.insert(format!("{path} by {tag}"));
            for (name, ty) in rest {
                members(&format!("{path}.{name}"), ty, lines);
            }
        }
        Some([(name, ty)]) => members(&format!("{path}|{name}"), ty, lines),
        _ => {
            lines.insert(format!("{path}|: {part}"));
        }
    }
}

/// The type a generated file declares, without comments and on one line; none for a file of constants.
fn declared(file: &str) -> Option<String> {
    let mut code = String::new();
    let mut rest = file;
    while let Some((before, comment)) = rest.split_once("/**") {
        code.push_str(before);
        rest = comment.split_once("*/").map_or("", |(_, after)| after);
    }
    code.push_str(rest);
    let from = code.find("export type ")?;
    let ty = code[from..].split_once('=')?.1;
    let ty = ty.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(ty.trim_end_matches(';').trim().to_owned())
}

/// Every member of `roots` and of the types they reach.
fn reached(types: &BTreeMap<String, String>, roots: &[&str]) -> BTreeSet<String> {
    let mut lines = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut next: Vec<String> = roots.iter().map(|&root| root.to_owned()).collect();
    while let Some(name) = next.pop() {
        let Some(ty) = types.get(&name) else {
            continue;
        };
        if !seen.insert(name.clone()) {
            continue;
        }
        let mut own = BTreeSet::new();
        members(&name, ty, &mut own);
        for line in &own {
            let ty = line.split_once(": ").map_or("", |(_, ty)| ty);
            next.extend(
                ty.split(|c: char| !c.is_alphanumeric() && c != '_')
                    .map(str::to_owned),
            );
        }
        lines.append(&mut own);
    }
    lines
}

/// The members of today.
fn of_today() -> BTreeSet<String> {
    let types = generated()
        .iter()
        .filter_map(|(file, text)| Some((file.strip_suffix(".ts")?.to_owned(), declared(text)?)))
        .collect();
    reached(&types, &ROOTS)
}

/// A member that came or went, and why pages from before still read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    came: bool,
    member: String,
    reason: String,
}

/// `types.txt`: the format it belongs to, the members as that format began and every change since, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Record {
    format: u32,
    began: BTreeSet<String>,
    changes: Vec<Change>,
}

impl Record {
    fn parse(text: &str) -> Record {
        let mut record = Record::default();
        for line in text.lines().filter(|line| !line.is_empty()) {
            if let Some(format) = line.strip_prefix("format ") {
                record.format = format.parse().unwrap();
            } else if let Some(change) = line.strip_prefix(['+', '-']) {
                let (member, reason) = change.split_once(" # ").unwrap_or((change, OPEN));
                record.changes.push(Change {
                    came: line.starts_with('+'),
                    member: member.trim().to_owned(),
                    reason: reason.trim().to_owned(),
                });
            } else {
                record.began.insert(line.to_owned());
            }
        }
        record
    }

    fn text(&self) -> String {
        let mut lines = vec![format!("format {}", self.format)];
        lines.extend(self.began.iter().cloned());
        lines.extend(self.changes.iter().map(|change| {
            let sign = if change.came { '+' } else { '-' };
            format!("{sign} {} # {}", change.member, change.reason)
        }));
        lines.join("\n") + "\n"
    }

    /// The members once every recorded change is made.
    fn now(&self) -> BTreeSet<String> {
        let mut members = self.began.clone();
        for change in &self.changes {
            if change.came {
                members.insert(change.member.clone());
            } else {
                members.remove(&change.member);
            }
        }
        members
    }

    /// The changes from the record to `today` that are not in it yet.
    fn missing(&self, today: &BTreeSet<String>) -> Vec<Change> {
        let known = self.now();
        let gone = known.difference(today).map(|member| Change {
            came: false,
            member: member.clone(),
            reason: OPEN.to_owned(),
        });
        let new = today.difference(&known).map(|member| Change {
            came: true,
            member: member.clone(),
            reason: harmless(&known, member).unwrap_or(OPEN).to_owned(),
        });
        gone.chain(new).collect()
    }

    /// The record brought to `today` as far as it goes without a person: a new format begins anew.
    fn updated(&self, format: u32, today: &BTreeSet<String>) -> Record {
        if self.format != format {
            return Record {
                format,
                began: today.clone(),
                changes: Vec::new(),
            };
        }
        let mut record = self.clone();
        record.changes.extend(self.missing(today));
        record
    }

    /// What is wrong with the record, for whoever changed a type.
    fn faults(&self, format: u32, today: &BTreeSet<String>) -> Vec<String> {
        if self.format != format {
            return vec![format!("it is of format {}, not {format}", self.format)];
        }
        let sign = |change: &Change| if change.came { '+' } else { '-' };
        let missing = self.missing(today);
        let missing = missing
            .iter()
            .map(|change| format!("not recorded: {} {}", sign(change), change.member));
        let open = self
            .changes
            .iter()
            .filter(|change| change.reason.is_empty() || change.reason == OPEN)
            .map(|change| format!("no reason: {} {}", sign(change), change.member));
        missing.chain(open).collect()
    }
}

/// Why the new `member` cannot trouble a page written while only `known` were there; none when it may.
fn harmless(known: &BTreeSet<String>, member: &str) -> Option<&'static str> {
    let path = member.split([':', ' ']).next().unwrap_or(member);
    let has = |start: &str| {
        known.iter().any(|line| {
            line.strip_prefix(start)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', ' ', '.', '|']))
        })
    };
    let marks = path.match_indices(['.', '|']);
    let ends = marks.map(|(at, _)| at).chain([path.len()]);
    // From the outside in: the first part of the path that is new decides.
    let first = ends.map(|end| &path[..end]).find(|part| !has(part))?;
    let of_a_variant = first.rfind(['.', '|']).map(|at| &first[at..=at]);
    match of_a_variant {
        None => Some("a new type: no older page holds one"),
        Some("|") => {
            let parent = &first[..first.rfind('|').unwrap_or(0)];
            let had_variants = known.iter().any(|line| {
                line.strip_prefix(parent)
                    .is_some_and(|rest| rest.starts_with('|'))
            });
            had_variants.then_some("a new variant: no older page holds one")
        }
        _ => first
            .ends_with('?')
            .then_some("optional: older pages leave it out"),
    }
}

fn file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/films/types.txt")
}

#[test]
fn the_types_of_a_film_change_with_a_new_format_or_a_reason() {
    let today = of_today();
    let mut record = Record::parse(&std::fs::read_to_string(file()).unwrap_or_default());
    if std::env::var_os("MTG_UPDATE_FILM_TYPES").is_some() {
        record = record.updated(FILM_FORMAT, &today);
        std::fs::write(file(), record.text()).unwrap();
    }
    let faults = record.faults(FILM_FORMAT, &today);
    assert!(
        faults.is_empty(),
        "The types stored replays are made of changed. Run MTG_UPDATE_FILM_TYPES=1 cargo test -p mtg-protocol \
         film_types:: and, for each line it leaves with `# ?` in {}, write why a page stored before still reads, or \
         make a new format (docs/replays.md, Formats).\n{}",
        file().display(),
        faults.join("\n")
    );
}

const NONE: [String; 0] = [];

const BEFORE: [(&str, &str); 3] = [
    ("Step", r"{ seq: number, kind: Kind, note?: string, }"),
    (
        "Kind",
        r#""Pass" | { "Draw": { player: Id, card: Id | null, } } | { "Say": string }"#,
    ),
    ("Id", "number"),
];

fn toy(changed: &[(&str, &str)]) -> BTreeSet<String> {
    let types = BEFORE
        .iter()
        .chain(changed)
        .map(|&(name, ty)| (name.to_owned(), ty.to_owned()))
        .collect();
    reached(&types, &["Step"])
}

#[test]
fn every_member_of_every_type_reached_has_a_line() {
    let want = [
        "Id: number",
        "Kind|Draw",
        "Kind|Draw.card: Id | null",
        "Kind|Draw.player: Id",
        "Kind|Pass",
        "Kind|Say: string",
        "Step",
        "Step.kind: Kind",
        "Step.note?: string",
        "Step.seq: number",
    ];
    assert!(toy(&[("Unreached", "number")]).iter().eq(want.iter()));
    let tagged = toy(&[(
        "Id",
        r#"{ "kind": "a", n: [Step, number], } | { "kind": "b", }"#,
    )]);
    let of_id = tagged.iter().filter(|line| line.starts_with("Id"));
    assert!(of_id.eq(["Id|a by kind", "Id|a.n: [Step, number]", "Id|b by kind"].iter()));
}

#[rstest]
#[case::an_optional_field("Step", r"{ seq: number, kind: Kind, note?: string, more?: Id, }", 0)]
#[case::a_variant(
    "Kind",
    r#""Pass" | "Win" | { "Draw": { player: Id, card: Id | null, } } | { "Say": string }"#,
    0
)]
#[case::a_variant_with_fields("Kind", r#""Pass" | { "Lose": { player: Id, } } | { "Draw": { player: Id, card: Id | null, } } | { "Say": string }"#, 0)]
#[case::a_field_of_a_new_type("Kind", r#""Pass" | { "Lose": Lost } | { "Draw": { player: Id, card: Id | null, } } | { "Say": string }"#, 0)]
#[case::a_field_that_must_be_there(
    "Step",
    r"{ seq: number, kind: Kind, note?: string, more: Id, }",
    1
)]
#[case::a_field_of_an_old_variant(
    "Kind",
    r#""Pass" | { "Draw": { player: Id, card: Id | null, now: number, } } | { "Say": string }"#,
    1
)]
#[case::a_field_gone("Step", r"{ seq: number, kind: Kind, }", 1)]
#[case::a_field_renamed("Step", r"{ number: number, kind: Kind, note?: string, }", 2)]
#[case::another_type("Id", "string", 2)]
#[case::a_variant_gone(
    "Kind",
    r#"{ "Draw": { player: Id, card: Id | null, } } | { "Say": string }"#,
    1
)]
fn a_change_needs_a_reason_unless_older_pages_leave_it_out(
    #[case] name: &str,
    #[case] ty: &str,
    #[case] open: usize,
) {
    let record = Record::default().updated(1, &toy(&[]));
    assert_eq!(record.faults(1, &toy(&[])), NONE);
    let lost = ("Lost", "{ by: number, }");
    let today = toy(&[(name, ty), lost]);
    assert_ne!(record.faults(1, &today), NONE);

    let updated = record.updated(1, &today);
    let faults = updated.faults(1, &today);
    assert_eq!(faults.len(), open, "{faults:?}");
    assert_eq!(Record::parse(&updated.text()), updated);
    let answered = Record::parse(&updated.text().replace("# ?", "# read by hand"));
    assert_eq!(answered.faults(1, &today), NONE);
    // Going back is a change too, whatever was said of the way there.
    assert_ne!(answered.faults(1, &toy(&[])), NONE);
    // A new format starts over.
    assert_ne!(answered.faults(2, &today), NONE);
    assert_eq!(answered.updated(2, &today).faults(2, &today), NONE);
}
