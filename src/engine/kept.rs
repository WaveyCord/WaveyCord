//! What patches found in a build of Discord, kept so that it is only looked for once. It is
//! only for the very build it was found in, and for the build of WaveyCord that found it.
use super::image::{Image, build_ids};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    env, fs, io,
    path::PathBuf,
    sync::{Mutex, PoisonError},
    time::SystemTime,
};

/// What each patch found, or why it does not fit, by its name.
pub type Found = BTreeMap<String, Result<Value, String>>;

#[derive(Serialize, Deserialize)]
struct File {
    /// The build of WaveyCord.
    by: String,
    found: Found,
}

/// How many builds of Discord there is something kept for.
const BUILDS: usize = 4;
/// Goes before what is relative to where the program is.
const RELATIVE: char = '@';

/// What was kept of this build before, and what has been found since.
static KNOWN: Mutex<Option<Found>> = Mutex::new(None);

/// What is known of the running program, if it is all there.
pub fn load(image: &Image) -> Option<Found> {
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if known.is_none() {
        *known = read(image);
    }
    known.clone()
}

/// Adds what was `found` to what is known of the running program.
pub fn save(image: &Image, found: Found) {
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_or_insert_default();
    known.extend(found);
    if let Err(error) = write(image, known) {
        eprintln!("[waveycord] What was found is not kept: {error}");
    }
}

fn place() -> io::Result<PathBuf> {
    let cache = match env::var_os("XDG_CACHE_HOME") {
        Some(path) => PathBuf::from(path),
        None => {
            let home = env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?;
            PathBuf::from(home).join(".cache")
        }
    };
    Ok(cache.join("waveycord-mod/found"))
}

fn read(image: &Image) -> Option<Found> {
    let [discord, ours] = build_ids()?;
    let text = fs::read_to_string(place().ok()?.join(format!("{discord}.json"))).ok()?;
    let mut file = serde_json::from_str::<File>(&text).ok()?;
    if file.by != ours {
        return None;
    }
    for value in file.found.values_mut().flatten() {
        placed(value, image)?;
    }
    Some(file.found)
}

fn write(image: &Image, found: &Found) -> io::Result<()> {
    let [discord, ours] = build_ids().ok_or_else(|| io::Error::other("a build has no id"))?;
    let mut found = found.clone();
    for value in found.values_mut().flatten() {
        relative(value, image);
    }
    let file = File { by: ours, found };
    let place = place()?;
    fs::create_dir_all(&place)?;
    let own = std::process::id();
    let partial = place.join(format!("{discord}.{own}.partial"));
    fs::write(&partial, serde_json::to_vec(&file)?)?;
    fs::rename(partial, place.join(format!("{discord}.json")))?;
    forget(&place)
}

/// Lets go of the builds that were looked at the longest ago.
fn forget(place: &PathBuf) -> io::Result<()> {
    let mut kept = fs::read_dir(place)?
        .flatten()
        .filter_map(|file| {
            let changed = file.metadata().ok()?.modified().ok()?;
            Some((changed, file.path()))
        })
        .collect::<Vec<(SystemTime, PathBuf)>>();
    kept.sort_unstable();
    for (_, old) in kept.iter().rev().skip(BUILDS) {
        fs::remove_file(old)?;
    }
    Ok(())
}

/// Calls `each` with every number and text in `value`.
fn walk(value: &mut Value, each: &mut impl FnMut(&mut Value)) {
    match value {
        Value::Array(values) => values.iter_mut().for_each(|value| walk(value, each)),
        Value::Object(values) => values.values_mut().for_each(|value| walk(value, each)),
        value => each(value),
    }
}

/// Minimum address treated as a program address when inspecting an offline ELF loaded at zero.
const OFFLINE_MIN_ADDR: usize = 0x10_000;

/// The address that `value` is, if it is one in the program.
fn address(value: &Value, image: &Image) -> Option<usize> {
    let at = usize::try_from(value.as_u64()?).ok()?;
    if image.base == 0 && at < OFFLINE_MIN_ADDR {
        return None;
    }
    image.segment(at).map(|_| at)
}

/// Has addresses in the program be relative to where it is, which changes with each start.
pub fn relative(value: &mut Value, image: &Image) {
    walk(value, &mut |value| {
        if let Some(at) = address(value, image) {
            *value = format!("{RELATIVE}{:x}", at - image.base).into();
        }
    });
}

/// The opposite of [`relative`], if all of them are in the program.
pub fn placed(value: &mut Value, image: &Image) -> Option<()> {
    let mut whole = true;
    walk(value, &mut |value| {
        let offset = value.as_str().and_then(|text| text.strip_prefix(RELATIVE));
        let Some(offset) = offset else { return };
        let at = usize::from_str_radix(offset, 16).ok();
        let at = at.and_then(|at| at.checked_add(image.base));
        match at.filter(|&at| image.segment(at).is_some()) {
            Some(at) => *value = at.into(),
            None => whole = false,
        }
    });
    whole.then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn offline_offsets_stay_integers_and_addresses_round_trip() {
        let image = Image::test(0, 0, 0x130_000, Some("deadbeef"));
        let found = json!({"function": 0x123456, "offset": 0x180, "names": ["a"], "none": null});
        let mut kept = found.clone();
        relative(&mut kept, &image);
        assert_eq!(kept["function"], "@123456");
        assert_eq!(kept["offset"], 0x180);
        placed(&mut kept, &image).unwrap();
        assert_eq!(kept, found);
        assert!(placed(&mut json!("@ffffffffffff"), &image).is_none());
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn addresses_are_kept_relative_and_nothing_else_is_changed() {
        let image = Image::loaded().unwrap();
        let code = image.segments.iter().find(|segment| segment.executable());
        let code = code.unwrap().addr + 64;
        let found = json!({"function": code, "offset": 0x4d98, "names": ["a", "b"], "none": null});
        let mut kept = found.clone();
        relative(&mut kept, &image);
        assert_eq!(kept["function"], format!("@{:x}", code - image.base));
        assert_eq!(kept["offset"], 0x4d98);
        placed(&mut kept, &image).unwrap();
        assert_eq!(kept, found);
        assert!(placed(&mut json!("@ffffffffffff"), &image).is_none());
    }
}
