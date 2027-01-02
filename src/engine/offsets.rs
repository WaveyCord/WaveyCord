//! Remote precomputed patch offsets for a specific Discord build.
use super::{
    image::Image,
    kept::{Found, placed},
    patch::Version,
};
use crate::{storage, web};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        Mutex, OnceLock, PoisonError,
        mpsc::{Receiver, channel},
    },
    time::Duration,
};

pub const SCHEMA: u32 = 1;

const BASE_URL: &str = "https://raw.githubusercontent.com/WaveyCord/discord-versions/main";
/// Storage folder holding the last fetched document per Discord version.
const KEPT: &str = "remote-offsets";
/// How long startup waits for remote offsets when no cached copy exists.
const PATIENCE: Duration = Duration::from_millis(1500);
/// How long startup waits for remote offsets when a cached copy is already available.
const IMPATIENCE: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub build_id: String,
    pub schema: u32,
    pub found: Found,
}

static ASKED: Mutex<Option<Receiver<Option<Document>>>> = Mutex::new(None);
static HELD: OnceLock<Option<Document>> = OnceLock::new();

fn place() -> Option<String> {
    let platform = if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    };
    Some(format!("{platform}-{arch}/{}", Version::running()?))
}

fn file() -> Option<String> {
    Some(format!("{}.json", Version::running()?))
}

/// Starts fetching remote offsets on a background thread.
pub(crate) fn ask() {
    let Some((place, file)) = place().zip(file()) else {
        return;
    };
    let (tell, told) = channel();
    *ASKED.lock().unwrap_or_else(PoisonError::into_inner) = Some(told);
    std::thread::spawn(move || tell.send(fetch(&place, &file)));
}

/// Fetches and caches remote offsets synchronously during update preparation.
pub(crate) fn prepare() {
    const LONGEST: Duration = Duration::from_secs(5);
    ask();
    let asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(told) = asked {
        let _ = told.recv_timeout(LONGEST);
    }
}

fn fetch(place: &str, file: &str) -> Option<Document> {
    let answer = web::get(&format!("{BASE_URL}/{place}/offsets.json"), &[]);
    let doc = match answer {
        Ok(answer) if answer.status == 200 => serde_json::from_str::<Document>(&answer.body)
            .ok()
            .filter(|doc| doc.schema == SCHEMA),
        _ => None,
    };
    if let Some(text) = doc.as_ref().and_then(|doc| serde_json::to_string(doc).ok()) {
        let _ = storage::save(KEPT, file, &text);
    }
    doc
}

fn held() -> Option<&'static Document> {
    HELD.get_or_init(|| {
        let kept = file()
            .and_then(|file| storage::read(KEPT, &file).ok())
            .and_then(|text| serde_json::from_str::<Document>(&text).ok());
        let asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner).take();
        match asked {
            Some(told) => {
                let patience = if kept.is_some() { IMPATIENCE } else { PATIENCE };
                told.recv_timeout(patience).ok().flatten().or(kept)
            }
            None => kept,
        }
    })
    .as_ref()
}

/// Returns validated offsets matching `image`'s exact build ID and schema, if any.
pub(crate) fn load(image: &Image) -> Option<Found> {
    validate(held()?.clone(), image)
}

fn validate(doc: Document, image: &Image) -> Option<Found> {
    if doc.schema != SCHEMA {
        return None;
    }
    let expected = image.build_id.as_deref()?;
    if expected.is_empty() || doc.build_id != expected {
        return None;
    }
    let mut validated = Found::new();
    for (name, entry) in doc.found {
        match entry {
            Ok(mut value) => {
                if placed(&mut value, image).is_some() {
                    validated.insert(name, Ok(value));
                }
            }
            Err(error) => {
                validated.insert(name, Err(error));
            }
        }
    }
    (!validated.is_empty()).then_some(validated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn document_round_trips_through_json() {
        let mut found = Found::new();
        found.insert("Alpha".into(), Ok(json!({"addr": "@100", "off": 8})));
        found.insert("Beta".into(), Err("missing".into()));
        let doc = Document {
            build_id: "abcdef".into(),
            schema: SCHEMA,
            found,
        };
        let text = serde_json::to_string(&doc).unwrap();
        let parsed: Document = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.build_id, "abcdef");
        assert_eq!(parsed.schema, SCHEMA);
        assert_eq!(parsed.found.len(), 2);
    }

    #[test]
    fn rejects_wrong_schema() {
        let image = Image::test(0x1000, 0x1000, 0x200, Some("abc"));
        let mut found = Found::new();
        found.insert("Alpha".into(), Ok(json!("@10")));
        let doc = Document {
            build_id: "abc".into(),
            schema: SCHEMA + 1,
            found,
        };
        assert!(validate(doc, &image).is_none());
    }

    #[test]
    fn rejects_mismatched_build_id() {
        let image = Image::test(0x1000, 0x1000, 0x200, Some("abc"));
        let mut found = Found::new();
        found.insert("Alpha".into(), Ok(json!("@10")));
        let doc = Document {
            build_id: "def".into(),
            schema: SCHEMA,
            found,
        };
        assert!(validate(doc, &image).is_none());
        let no_id = Image::test(0x1000, 0x1000, 0x200, None);
        let doc = Document {
            build_id: "abc".into(),
            schema: SCHEMA,
            found: Found::from([("Alpha".into(), Ok(json!("@10")))]),
        };
        assert!(validate(doc, &no_id).is_none());
    }

    #[test]
    fn drops_out_of_bounds_entries_and_keeps_valid_ones() {
        let image = Image::test(0x1000, 0x1000, 0x200, Some("abc"));
        let mut found = Found::new();
        found.insert("Valid".into(), Ok(json!({"fn": "@40", "off": 12})));
        found.insert("OutOfBounds".into(), Ok(json!({"fn": "@fff"})));
        found.insert("Failed".into(), Err("not found".into()));
        let doc = Document {
            build_id: "abc".into(),
            schema: SCHEMA,
            found,
        };
        let validated = validate(doc, &image).unwrap();
        assert_eq!(
            validated.get("Valid"),
            Some(&Ok(json!({"fn": 0x1040, "off": 12})))
        );
        assert!(!validated.contains_key("OutOfBounds"));
        assert_eq!(validated.get("Failed"), Some(&Err("not found".into())));
    }
}
