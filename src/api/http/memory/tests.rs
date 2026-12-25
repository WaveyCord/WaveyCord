use super::{
    heap::{Buffer, Heap},
    json::{Entry, Json, Objects},
};
use std::alloc::{Layout, alloc, dealloc};
use std::ffi::c_void;

unsafe extern "C" fn take(size: usize, align: usize) -> *mut u8 {
    unsafe { alloc(Layout::from_size_align(size, align).unwrap()) }
}

unsafe extern "C" fn free(at: *mut u8, size: usize, align: usize) {
    unsafe { dealloc(at, Layout::from_size_align(size, align).unwrap()) }
}

unsafe extern "C" fn new(out: *mut Json) -> *mut Json {
    let words = [0, align_of::<Entry>(), 0, 0, 0, 0, 0, 0, 0];
    unsafe { out.write(Json(words)) };
    out
}

/// Keeps the entries where Discord's objects do, in a new buffer each time.
unsafe extern "C" fn insert(
    _: *mut [usize; 10],
    object: *mut Json,
    key: *const Buffer,
    value: *const Json,
) -> *mut c_void {
    let heap = Heap { alloc: take, free };
    unsafe {
        let words = &mut (*object).0;
        let length = words[2];
        let entries = heap.room::<Entry>(length + 1);
        let old = std::ptr::with_exposed_provenance::<Entry>(words[1]);
        entries.copy_from_nonoverlapping(old, length);
        entries.add(length).write(Entry {
            key: key.read(),
            value: value.read(),
            hash: 0,
        });
        words[..3].copy_from_slice(&[length + 1, entries.expose_provenance(), length + 1]);
    }
    std::ptr::null_mut()
}

#[test]
fn json_comes_back_as_it_went() {
    let value = serde_json::json!({
        "none": null, "yes": true, "no": false, "text": "a \u{1F600}", "empty": "",
        "numbers": [0, u64::MAX, -5, 1.5], "nested": { "list": [[], {}] },
    });
    let heap = Heap { alloc: take, free };
    let json = Json::new(&value, &heap, &Objects { new, insert });
    assert_eq!(unsafe { json.read() }, value);
}
