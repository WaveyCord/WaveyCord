use super::*;
use std::path::Path;

const fn version(build: u32) -> Option<Version> {
    Some(Version([2, 0, build]))
}

#[test]
fn versions_are_read_from_where_discord_is() {
    let path = Path::new("/home/a/phoenix-2.0.102227/bin/discord-phoenix");
    assert_eq!(Version::of(path), version(102_227));
    assert_eq!(Version::of(Path::new("/opt/discord-phoenix")), None);
    assert_eq!(Version::parse("2.0"), None);
    assert!(Version([2, 0, 9]) < Version([2, 0, 10]));
}

#[test]
fn a_patch_is_only_for_its_versions() {
    let patch = Patch::<()> {
        min_version: version(5),
        max_version: version(7),
        ..Patch::BASE
    };
    let fits = [4, 5, 7, 8].map(|build| patch.is_for(version(build)));
    assert_eq!(fits, [false, true, true, false]);
    assert!(!patch.is_for(None));
    assert!(Patch::<()>::BASE.is_for(None));
}

#[test]
fn floats_and_the_first_six_are_not_on_the_stack() {
    type Few = unsafe extern "C" fn(usize, *const u8, f32) -> u8;
    type Many = unsafe extern "C" fn(usize, usize, usize, usize, usize, usize, f32, u8, bool) -> u8;
    assert_eq!((Few::ON_STACK, Many::ON_STACK), (0, 2));
}
