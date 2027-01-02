use super::*;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn indexes_this_very_program() {
    #[inline(never)]
    fn callee() -> &'static [u8] {
        std::hint::black_box(b"a marker only this test holds")
    }
    let path = std::env::current_exe().unwrap();
    let index = Index::new(Image::open(&path).unwrap()).unwrap();
    assert!(!callee().is_empty());
    let users = index.users(b"a marker only this test holds");
    assert!(!users.is_empty());
    assert!(users.iter().any(|&user| index.call_sites(user).count() > 0));
    assert!(users.iter().all(|&user| !index.code(user).is_empty()));
    let location = index
        .image
        .segments
        .iter()
        .filter(|segment| !segment.executable())
        .flat_map(|segment| (segment.addr..segment.addr + segment.bytes.len()).step_by(8))
        .filter_map(|at| index.location(at))
        .find(|location| location.file.ends_with(".rs"));
    assert!(location.is_some());
}

/// Against Discord's own binary: `WAVEYCORD_BINARY=... cargo test -- --ignored`.
#[test]
#[ignore = "needs WAVEYCORD_BINARY"]
fn indexes_discord() {
    let path = std::env::var_os("WAVEYCORD_BINARY").expect("WAVEYCORD_BINARY");
    let started = std::time::Instant::now();
    let image = Image::open(path.as_ref()).unwrap();
    let opened = started.elapsed();
    let index = Index::new(image).unwrap();
    println!(
        "opened {opened:?}, indexed {:?}",
        started.elapsed() - opened
    );
    assert!(index.functions.len() > 100_000);
}
