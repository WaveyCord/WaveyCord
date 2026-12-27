//! JSON as it was written: with its fields in their order.
use crate::plugins::dev_tools::originals::secrets::{HIDDEN, private};
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) enum Json {
    /// `null`, a number, `true` or `false`, as it is written.
    Plain(String),
    Text(String),
    List(Vec<Json>),
    Fields(Vec<(String, Json)>),
}

pub(in super::super) fn read(text: &str) -> Option<Json> {
    // A lone number or word is as good as text.
    let starts = text.trim_start().starts_with(['{', '[']);
    starts.then(|| serde_json::from_str(text).ok()).flatten()
}

impl Json {
    pub(super) fn count(&self) -> Option<usize> {
        match self {
            Self::List(all) => Some(all.len()),
            Self::Fields(all) => Some(all.len()),
            _ => None,
        }
    }

    /// Writes it in one line, with what is private if `all` is to show.
    pub(in super::super) fn write(&self, all: bool) -> String {
        let mut out = String::new();
        self.put(all, &mut out);
        out
    }

    fn put(&self, all: bool, out: &mut String) {
        let quoted = |text: &str| serde_json::Value::from(text).to_string();
        match self {
            Self::Plain(text) => out.push_str(text),
            Self::Text(text) => out.push_str(&quoted(text)),
            Self::List(list) => {
                out.push('[');
                for (at, one) in list.iter().enumerate() {
                    if at > 0 {
                        out.push(',');
                    }
                    one.put(all, out);
                }
                out.push(']');
            }
            Self::Fields(fields) => {
                out.push('{');
                for (at, (name, one)) in fields.iter().enumerate() {
                    if at > 0 {
                        out.push(',');
                    }
                    out.push_str(&quoted(name));
                    out.push(':');
                    if !all && one.hides(name) {
                        out.push_str(&quoted(HIDDEN));
                    } else {
                        one.put(all, out);
                    }
                }
                out.push('}');
            }
        }
    }

    /// Whether this is private as the field `name`. Nothing can be told from there being none.
    pub(super) fn hides(&self, name: &str) -> bool {
        const NOTHING: [&str; 3] = ["null", "true", "false"];
        let nothing = matches!(self, Self::Plain(text) if NOTHING.contains(&text.as_str()));
        // What is in others is looked at by itself.
        !nothing && self.count().is_none() && private(name)
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(Any)
    }
}

struct Any;

impl<'de> Visitor<'de> for Any {
    type Value = Json;

    fn expecting(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str("JSON")
    }

    fn visit_unit<E>(self) -> Result<Json, E> {
        Ok(Json::Plain("null".into()))
    }

    fn visit_bool<E>(self, it: bool) -> Result<Json, E> {
        Ok(Json::Plain(it.to_string()))
    }

    fn visit_u64<E>(self, it: u64) -> Result<Json, E> {
        Ok(Json::Plain(it.to_string()))
    }

    fn visit_i64<E>(self, it: i64) -> Result<Json, E> {
        Ok(Json::Plain(it.to_string()))
    }

    fn visit_f64<E>(self, it: f64) -> Result<Json, E> {
        Ok(Json::Plain(serde_json::Value::from(it).to_string()))
    }

    fn visit_str<E>(self, it: &str) -> Result<Json, E> {
        Ok(Json::Text(it.to_owned()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Json, A::Error> {
        let mut all = Vec::new();
        while let Some(one) = from.next_element()? {
            all.push(one);
        }
        Ok(Json::List(all))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Json, A::Error> {
        let mut all = Vec::new();
        while let Some(one) = from.next_entry()? {
            all.push(one);
        }
        Ok(Json::Fields(all))
    }
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn it_stays_as_it_was_written() {
        let text = r#"{"b":1,"a":[null,true,-2,1.5,"x\n"],"c":{}}"#;
        assert_eq!(read(text).unwrap().write(true), text);
        assert!(read("12").is_none() && read("{").is_none());
    }

    #[test]
    fn only_values_that_are_private_hide() {
        let text = r#"{"token":"abc","email":null,"user":{"email":"a@b","id":"1"}}"#;
        let written = read(text).unwrap().write(false);
        assert!(!written.contains("abc") && !written.contains("a@b"));
        assert!(written.contains(r#""email":null"#) && written.contains(r#""id":"1""#));
    }
}
