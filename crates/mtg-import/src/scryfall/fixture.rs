//! A Scryfall object as a fixture file: pretty-printed with the keys in the object's order, as `zcat ... | jq` prints it.

use std::fmt;

use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq, Serializer};
use serde::{Deserialize, Serialize};

/// A JSON value that keeps the order of its keys.
#[derive(Debug, Clone, PartialEq)]
enum Ordered {
    Null,
    Bool(bool),
    Number(serde_json::Number),
    Text(String),
    List(Vec<Ordered>),
    Object(Vec<(String, Ordered)>),
}

struct OrderedVisitor;

impl<'de> Visitor<'de> for OrderedVisitor {
    type Value = Ordered;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON value")
    }
    fn visit_unit<E>(self) -> Result<Ordered, E> {
        Ok(Ordered::Null)
    }
    fn visit_bool<E>(self, value: bool) -> Result<Ordered, E> {
        Ok(Ordered::Bool(value))
    }
    fn visit_i64<E>(self, value: i64) -> Result<Ordered, E> {
        Ok(Ordered::Number(value.into()))
    }
    fn visit_u64<E>(self, value: u64) -> Result<Ordered, E> {
        Ok(Ordered::Number(value.into()))
    }
    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Ordered, E> {
        serde_json::Number::from_f64(value)
            .map(Ordered::Number)
            .ok_or_else(|| E::custom("a number that is not finite"))
    }
    fn visit_str<E>(self, value: &str) -> Result<Ordered, E> {
        Ok(Ordered::Text(value.to_owned()))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Ordered, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(Ordered::List(items))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered, A::Error> {
        let mut entries = Vec::new();
        while let Some(entry) = map.next_entry()? {
            entries.push(entry);
        }
        Ok(Ordered::Object(entries))
    }
}

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(OrderedVisitor)
    }
}

impl Serialize for Ordered {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Ordered::Null => serializer.serialize_unit(),
            Ordered::Bool(value) => serializer.serialize_bool(*value),
            Ordered::Number(value) => value.serialize(serializer),
            Ordered::Text(value) => serializer.serialize_str(value),
            Ordered::List(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            Ordered::Object(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

/// One JSON record as a fixture file: pretty-printed with two spaces, the keys in their order, a final newline.
pub fn fixture_text(bytes: &[u8]) -> Result<String, serde_json::Error> {
    let value: Ordered = serde_json::from_slice(bytes)?;
    let mut text = serde_json::to_string_pretty(&value)?;
    text.push('\n');
    Ok(text)
}

#[cfg(test)]
mod tests {
    //! Goal: a record printed as a fixture is byte for byte the corpus fixture `jq` printed (key order, numbers,
    //! nested faces, non-ASCII text).
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use rstest::rstest;

    use super::*;

    fn corpus(name: &str) -> String {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cards/tests/fixtures/corpus");
        std::fs::read_to_string(dir.join(name)).unwrap()
    }

    fn compact(text: &str) -> String {
        serde_json::to_string(&serde_json::from_str::<Ordered>(text).unwrap()).unwrap()
    }

    #[rstest]
    #[case("eureka_moment.json")]
    #[case("lightning_bolt.json")]
    #[case("fire_ice.json")]
    #[case("delver_of_secrets_insectile_aberration.json")]
    #[case("legolas_greenleaf.json")]
    fn a_compact_record_prints_as_its_corpus_fixture(#[case] name: &str) {
        let fixture = corpus(name);
        assert_eq!(fixture_text(compact(&fixture).as_bytes()).unwrap(), fixture);
    }

    #[rstest]
    #[case::keys_in_their_order(r#"{"b":1,"a":[]}"#, "{\n  \"b\": 1,\n  \"a\": []\n}\n")]
    #[case::a_float_stays_a_float(r#"{"cmc":4.0}"#, "{\n  \"cmc\": 4.0\n}\n")]
    #[case::text_unescaped(r#"{"t":"— \"x\""}"#, "{\n  \"t\": \"\u{2014} \\\"x\\\"\"\n}\n")]
    fn a_record_prints_like_jq(#[case] record: &str, #[case] printed: &str) {
        assert_eq!(fixture_text(record.as_bytes()).unwrap(), printed);
    }

    #[test]
    fn a_broken_record_is_an_error() {
        assert!(fixture_text(b"{\"a\":").is_err());
    }
}
