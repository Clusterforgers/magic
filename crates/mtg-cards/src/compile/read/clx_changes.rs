//! clx: several changes of one subject. The other writers word each change alone ("equipped creature has flying"); here
//! the subject is said once and the changes after it, in any order and with a verb said once for those that share it:
//! "gets +2/+2, has flying and ward {1}, and can't be blocked".

use serde_json::{Value, json};

use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::{Script, Stood, Swap, Whole};

/// The verbs a change opens with.
const VERBS: [&str; 18] = [
    "gets", "get", "gains", "gain", "has", "have", "is", "are", "can't", "loses", "lose",
    "doesn't", "don't", "becomes", "become", "attacks", "attack", "can",
];

/// The most changes of one subject.
const CHANGES: usize = 6;

/// A wording of one change: what it was asked for as, the subject, the verb and the words after it.
struct Change {
    /// The change as the others were asked for it.
    stood: Stood,
    /// The words of the subject.
    subject: Vec<String>,
    /// The verb.
    verb: String,
    /// What follows it.
    rest: Vec<String>,
}

impl Script<'_> {
    /// The places after a static ability with several changes, without its condition.
    pub(super) fn static_changes(&self, body: &Value, place: &Place) -> Vec<Place> {
        let known = ["affected", "mods"];
        if Self::fields(body, &known).is_none() {
            return Vec::new();
        }
        self.changes(body, &[], place, None, Self::static_stoods)
    }

    /// What the other writers are asked for a static ability with one change.
    pub(super) fn static_stoods(changed: &Value) -> Vec<Stood> {
        let ability = json!({ "Static": changed });
        let mut all = vec![Self::stood_whole(&ability)];
        for swap in Swap::of(&ability).into_iter().filter(|swap| !swap.each) {
            let mut stood = Self::stood_whole(&swap.data);
            stood.group = swap.group;
            stood.amounts = swap.amounts;
            all.push(stood);
        }
        all
    }

    /// The places after the changes of a step for a time, without the words of the time.
    pub(super) fn changes_for_a_time(&self, body: &Value, place: &Place) -> Vec<Place> {
        let tail: Vec<String> = match body["duration"].as_str() {
            Some("UntilEndOfTurn") => "until end of turn",
            Some("UntilYourNextTurn") => "until your next turn",
            _ => return Vec::new(),
        }
        .split(' ')
        .map(str::to_owned)
        .collect();
        self.changes(body, &tail, place, None, |changed| {
            let steps = [json!({ "Continuous": changed })];
            [Whole::Said, Whole::All]
                .into_iter()
                .filter_map(|whole| self.stood(&steps, place, whole))
                .collect::<Vec<_>>()
        })
    }

    /// The places after a step that changes one subject in several ways for a time.
    pub(super) fn step_changes(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = self.clread12_becomes(body, place);
        let known = ["affected", "mods", "duration"];
        let (true, Some(time)) = (
            Self::fields(body, &known).is_some(),
            match body["duration"].as_str() {
                Some("UntilEndOfTurn") => Some("until end of turn"),
                Some("UntilYourNextTurn") => Some("until your next turn"),
                _ => None,
            },
        ) else {
            return found;
        };
        for on in self.changes_for_a_time(body, place) {
            found.extend(self.lit(&on, time));
        }
        if self.opened_by(time, place) {
            found.extend(self.changes_for_a_time(body, place));
        }
        if let Some(on) = self.lit(place, &format!("{time} ,")) {
            found.extend(self.changes_for_a_time(body, &on));
        }
        found
    }

    /// The places after the subject of changes: "creatures you control", "each Human", "~".
    fn changed(&self, who: &Value, place: &Place) -> Vec<Place> {
        let Some(sel) = who.get("Each").and_then(Value::as_array) else {
            return Self::places(self.object(who, place));
        };
        let mut found: Vec<Place> = (self.group(sel, true, place).into_iter())
            .map(|(on, _)| on)
            .collect();
        for (word, many) in [("each", false), ("all", true)] {
            if let Some(on) = self.lit(place, word) {
                found.extend(self.group(sel, many, &on).into_iter().map(|(on, _)| on));
            }
        }
        found
    }

    /// A keyword no other writer words of this subject, by its own words: the same change with flying in its place.
    fn other_keyword(
        body: &Value,
        change: &Value,
        tail: &[String],
        stoods: &impl Fn(&Value) -> Vec<Stood>,
    ) -> Vec<(Stood, Vec<String>)> {
        let Some(words) = change
            .get("AddKeyword")
            .filter(|_| tail.is_empty())
            .and_then(|keyword| {
                let of_table = || super::czc_words::texts("kw", keyword).into_iter().next();
                super::clx_amounts::plain_keyword(keyword).or_else(of_table)
            })
        else {
            return Vec::new();
        };
        let words: Vec<String> = words.split(' ').map(str::to_owned).collect();
        let mut one = body.clone();
        one["mods"] = json!([{ "AddKeyword": "Flying" }]);
        stoods(&one)
            .into_iter()
            .map(|stood| (stood, words.clone()))
            .collect()
    }

    /// The changes of a body, each with its wordings by the other writers as `stoods` asks for them, without `tail`;
    /// after `said` the subject is read already.
    #[allow(clippy::too_many_lines)]
    pub(super) fn changes(
        &self,
        body: &Value,
        tail: &[String],
        place: &Place,
        said: Option<&Place>,
        stoods: impl Fn(&Value) -> Vec<Stood>,
    ) -> Vec<Place> {
        let mods = list(body, "mods");
        // What takes abilities away says nothing of those the same step gives, so their order would go unsaid.
        let takes = mods.iter().any(|change| {
            let kind = change
                .as_str()
                .or_else(|| entry(change).map(|(kind, _)| kind));
            kind.is_some_and(|kind| kind.starts_with("Lose") || kind.starts_with("Remove"))
        });
        if !(1..=CHANGES).contains(&mods.len()) || takes {
            return Vec::new();
        }
        let mut worded: Vec<Vec<Change>> = Vec::new();
        for change in mods {
            let mut one = body.clone();
            one["mods"] = json!([change]);
            // "~ gets +2/+2" for good is on no card, so the card is asked for as what it is attached to.
            let host = said.is_none()
                && one["affected"] == "This"
                && !change.to_string().contains("\"Attached\"");
            let mut asked: Vec<(Stood, bool)> = stoods(&one)
                .into_iter()
                .map(|stood| (stood, false))
                .collect();
            if host {
                one["affected"] = json!("Attached");
                asked.extend(stoods(&one).into_iter().map(|stood| (stood, true)));
            }
            let mut wordings = Vec::new();
            for (stood, host) in asked {
                for words in self.leaf(&stood.ability).iter() {
                    let Some(words) = words.strip_suffix(tail) else {
                        continue;
                    };
                    if let Some(at) = words.iter().position(|word| VERBS.contains(&word.as_str())) {
                        wordings.push(Change {
                            stood: stood.clone(),
                            subject: if host {
                                vec!["~".to_owned()]
                            } else {
                                words[..at].to_vec()
                            },
                            verb: words[at].clone(),
                            rest: words[at + 1..].to_vec(),
                        });
                    }
                }
                if !wordings.is_empty() {
                    break;
                }
            }
            if wordings.is_empty() {
                wordings = Self::other_keyword(body, change, tail, &stoods)
                    .into_iter()
                    .flat_map(|(stood, words)| {
                        let leaf = self.leaf(&stood.ability);
                        let mut found = Vec::new();
                        for said in leaf.iter() {
                            // The words of flying, said last, are where the keyword's own go.
                            if let Some(head) = said
                                .strip_suffix(tail)
                                .and_then(|said| said.strip_suffix(&["flying".to_owned()]))
                                && let Some((verb, subject)) = head.split_last()
                                && VERBS.contains(&verb.as_str())
                            {
                                found.push(Change {
                                    stood: stood.clone(),
                                    subject: subject.to_vec(),
                                    verb: verb.clone(),
                                    rest: words.clone(),
                                });
                            }
                        }
                        found
                    })
                    .collect();
            }
            if wordings.is_empty() && !super::czc_words::has_rows("mod", change) {
                return Vec::new();
            }
            worded.push(wordings);
        }
        let mut found = Vec::new();
        // (the changes left, the last verb, the place)
        let mut ways: Vec<(Vec<usize>, Option<String>, Place)> = Vec::new();
        if let Some(said) = said {
            ways.push(((0..mods.len()).collect(), None, said.clone()));
        }
        for change in worded.iter().flatten().filter(|_| said.is_none()) {
            for on in self.follow(&change.subject, &change.stood, place, !tail.is_empty()) {
                let on = Self::with_reals(on, &change.stood.reals);
                if !ways.iter().any(|(_, _, known)| known.at == on.at) {
                    ways.push(((0..mods.len()).collect(), None, on));
                }
            }
        }
        // Of changes only the table words the subject is said by itself.
        if ways.is_empty() && worded.iter().all(Vec::is_empty) {
            for on in self.changed(&body["affected"], place) {
                ways.push(((0..mods.len()).collect(), None, on));
            }
        }
        while let Some((left, verb, on)) = ways.pop() {
            if !self.work() {
                return Vec::new();
            }
            if left.is_empty() {
                found.push(on);
                continue;
            }
            // The list closes with "and"; between others there is a comma, or an "and" of two that share a verb.
            let joints: &[&str] = match (verb.is_some(), left.len()) {
                (false, _) => &[""],
                (true, 1) if verb.as_deref() == Some("can't") => &["and", ", and", "or"],
                (true, 1) => &["and", ", and"],
                (true, _) if verb.as_deref() == Some("can't") => &[",", "and", "or"],
                (true, _) => &[",", "and"],
            };
            for joint in joints {
                let start = if joint.is_empty() {
                    Some(on.clone())
                } else {
                    self.lit(&on, joint)
                };
                let Some(start) = start else { continue };
                for &index in &left {
                    let rest: Vec<usize> = left.iter().copied().filter(|&at| at != index).collect();
                    if *joint != "or" {
                        let ends = self.worded_change(&mods[index], verb.as_deref(), &start);
                        ways.extend(
                            (ends.into_iter()).map(|(verb, on)| (rest.clone(), Some(verb), on)),
                        );
                    }
                    for change in &worded[index] {
                        // "Can't attack or block" says the verb once.
                        let mut after: Vec<Place> = Vec::new();
                        if *joint != "or" {
                            after.extend(self.lit(&start, &change.verb));
                        }
                        if verb.as_ref() == Some(&change.verb) {
                            after.push(start.clone());
                        }
                        for on in after {
                            for on in self.follow(&change.rest, &change.stood, &on, false) {
                                let way = (rest.clone(), Some(change.verb.clone()), on);
                                if !ways.contains(&way) {
                                    ways.push(way);
                                }
                            }
                        }
                    }
                }
            }
        }
        Self::few(&mut found);
        found
    }
}
