//! How this build of Discord keeps requests, responses and JSON in memory.
use std::{
    ffi::c_void,
    mem::ManuallyDrop,
    sync::{Arc, OnceLock, atomic::AtomicPtr, atomic::Ordering},
};

/// Discord's allocator. What it is given to free must come from it.
#[derive(Clone, Copy)]
pub struct Heap {
    pub alloc: unsafe extern "C" fn(usize, usize) -> *mut u8,
    pub free: unsafe extern "C" fn(*mut u8, usize, usize),
}

pub static HEAP: OnceLock<Heap> = OnceLock::new();

impl Heap {
    /// A copy of `bytes`, aligned to `align`. Running out of memory is fatal
    /// here, as it is in the rest of Discord.
    pub fn copy(&self, bytes: &[u8], align: usize) -> *mut u8 {
        if bytes.is_empty() {
            return std::ptr::without_provenance_mut(align);
        }
        // SAFETY: a fresh buffer of that size.
        unsafe {
            let buffer = (self.alloc)(bytes.len(), align);
            if buffer.is_null() {
                std::process::abort();
            }
            buffer.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            buffer
        }
    }

    /// Memory for `count` of `T`.
    pub fn room<T>(&self, count: usize) -> *mut T {
        if count == 0 {
            return std::ptr::without_provenance_mut(align_of::<T>());
        }
        // SAFETY: a fresh buffer of that size.
        let buffer = unsafe { (self.alloc)(count * size_of::<T>(), align_of::<T>()) };
        if buffer.is_null() {
            std::process::abort();
        }
        buffer.cast::<c_void>().cast()
    }

    pub fn text(&self, bytes: &[u8]) -> Buffer {
        Buffer {
            capacity: bytes.len(),
            start: self.copy(bytes, 1),
            length: bytes.len(),
        }
    }
}

/// A `Vec<u8>` or `String`.
#[repr(C)]
pub struct Buffer {
    pub capacity: usize,
    pub start: *mut u8,
    pub length: usize,
}

impl Buffer {
    pub unsafe fn bytes(&self) -> &[u8] {
        if self.length == 0 {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(self.start, self.length) }
    }

    /// Puts `bytes` in place of what it holds.
    pub unsafe fn replace(&mut self, heap: &Heap, bytes: &[u8]) {
        let old = std::mem::replace(self, heap.text(bytes));
        unsafe { old.release(heap) };
    }

    /// Frees it, after which it must not be used again.
    pub unsafe fn release(&self, heap: &Heap) {
        if self.capacity > 0 {
            unsafe { (heap.free)(self.start, self.capacity, 1) };
        }
    }
}

/// A `bytes::Bytes`: a slice, and how to share and free what it is part of.
#[repr(C)]
pub struct Shared {
    methods: *const Methods,
    start: *const u8,
    length: usize,
    owner: AtomicPtr<c_void>,
}

#[repr(C)]
struct Methods {
    clone: unsafe extern "C" fn(&AtomicPtr<c_void>, *const u8, usize) -> Shared,
    into_vec: unsafe extern "C" fn(*mut c_void, *const u8, usize) -> Buffer,
    into_mut: unsafe extern "C" fn(*mut c_void, *const u8, usize) -> Growing,
    unique: unsafe extern "C" fn(&AtomicPtr<c_void>) -> bool,
    drop: unsafe extern "C" fn(*mut c_void, *const u8, usize),
}

/// A `bytes::BytesMut`.
#[repr(C)]
struct Growing {
    start: *mut u8,
    length: usize,
    capacity: usize,
    /// 1 for a buffer of its own.
    kind: usize,
}

/// For bytes that belong to an `Arc<Vec<u8>>` of ours.
static OURS: Methods = Methods {
    clone: ours_clone,
    into_vec: ours_into_vec,
    into_mut: ours_into_mut,
    unique: ours_unique,
    drop: ours_drop,
};

impl Shared {
    pub fn new(bytes: Vec<u8>) -> Self {
        let bytes = Arc::new(bytes);
        Self {
            methods: &OURS,
            start: bytes.as_ptr(),
            length: bytes.len(),
            owner: AtomicPtr::new(Arc::into_raw(bytes).cast_mut().cast()),
        }
    }

    pub unsafe fn bytes(&self) -> &[u8] {
        if self.length == 0 {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(self.start, self.length) }
    }

    /// Lets go of these bytes, which must not be used again.
    pub unsafe fn release(&self) {
        let owner = self.owner.load(Ordering::Acquire);
        unsafe { ((*self.methods).drop)(owner, self.start, self.length) };
    }
}

unsafe extern "C" fn ours_clone(
    owner: &AtomicPtr<c_void>,
    start: *const u8,
    length: usize,
) -> Shared {
    let owner = owner.load(Ordering::Acquire);
    unsafe { Arc::increment_strong_count(owner.cast::<Vec<u8>>()) };
    Shared {
        methods: &OURS,
        start,
        length,
        owner: AtomicPtr::new(owner),
    }
}

unsafe extern "C" fn ours_into_vec(owner: *mut c_void, start: *const u8, length: usize) -> Buffer {
    unsafe {
        let copy = HEAP.wait().text(std::slice::from_raw_parts(start, length));
        ours_drop(owner, start, length);
        copy
    }
}

unsafe extern "C" fn ours_into_mut(owner: *mut c_void, start: *const u8, length: usize) -> Growing {
    let copy = unsafe { ours_into_vec(owner, start, length) };
    Growing {
        start: copy.start,
        length: copy.length,
        capacity: copy.capacity,
        kind: 1,
    }
}

/// Never, so that Discord copies the bytes rather than taking our buffer over.
unsafe extern "C" fn ours_unique(_: &AtomicPtr<c_void>) -> bool {
    false
}

unsafe extern "C" fn ours_drop(owner: *mut c_void, _: *const u8, _: usize) {
    drop(unsafe { Arc::from_raw(owner.cast::<Vec<u8>>()) });
}

/// An `http::HeaderMap`. Its slots find a header by hash; headers with more than
/// one value keep the others in `more`.
#[repr(C)]
pub struct Headers {
    danger: [usize; 3],
    capacity: usize,
    entries: *mut Header,
    length: usize,
    more: [usize; 3],
    slots: *mut u8,
    slot_count: usize,
    mask: usize,
}

#[repr(C)]
struct Header {
    links: [usize; 3],
    value: Shared,
    sensitive: usize,
    /// Without methods, `start` is the number of a standard name.
    name: Shared,
    hash: usize,
}

const _: () = assert!(size_of::<Headers>() == 96);
const _: () = assert!(size_of::<Header>() == 104);
const _: () = assert!(size_of::<Shared>() == 32);
const _: () = assert!(size_of::<Buffer>() == 24);

/// No request or response has near as many headers.
const MOST_HEADERS: usize = 256;
/// The numbers of the standard names plugins may see. Those that carry
/// credentials are left out on purpose.
const NAMES: [(usize, &str); 8] = [
    (0, "accept"),
    (3, "accept-language"),
    (29, "content-type"),
    (32, "date"),
    (48, "origin"),
    (55, "referer"),
    (58, "retry-after"),
    (70, "user-agent"),
];
impl Headers {
    unsafe fn entries(&self) -> &[Header] {
        if self.length == 0 || self.length > MOST_HEADERS {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(self.entries, self.length) }
    }

    /// The headers that have a name plugins may see.
    pub unsafe fn list(&self) -> Vec<(String, String)> {
        unsafe { self.entries() }
            .iter()
            .filter_map(|header| {
                let name = if header.name.methods.is_null() {
                    let number = header.name.start.addr() & 0xFF;
                    let (_, name) = NAMES.iter().find(|(known, _)| *known == number)?;
                    (*name).to_owned()
                } else {
                    std::str::from_utf8(unsafe { header.name.bytes() })
                        .ok()?
                        .to_owned()
                };
                let value = std::str::from_utf8(unsafe { header.value.bytes() }).ok()?;
                Some((name, value.to_owned()))
            })
            .collect()
    }
}

/// A request, as Discord's API client hands it to its transport.
#[repr(C)]
pub struct Request {
    pub headers: Headers,
    /// Whether to follow redirects: a kind, and an `Arc` when it is shared.
    pub redirect: [usize; 3],
    pub body: Body,
    pub url: Buffer,
    timeouts: [usize; 6],
    /// An `http::Method`, whose first byte is its number.
    pub method: [u8; 24],
    /// Numbers that tell requests apart, the second counting them.
    pub ids: [usize; 3],
    /// The name of its route, an `Arc<str>`.
    pub route: [usize; 2],
    pub label: [usize; 5],
    flags: usize,
}

#[repr(C)]
pub struct Body {
    pub kind: usize,
    pub bytes: Shared,
    rest: [usize; 2],
}

pub const NO_BODY: usize = 2;
pub const BYTES: usize = 3;

const _: () = {
    use crate::engine::find::http;
    assert!(size_of::<Request>() == 0x168);
    assert!(std::mem::offset_of!(Request, body) as u64 == http::BODY);
    assert!(std::mem::offset_of!(Request, timeouts) as u64 == http::TIMEOUTS);
};

/// A `Box<dyn _>`, or a pointer to what one holds.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Object {
    pub data: *mut c_void,
    pub methods: *const usize,
}

/// A boxed future of Discord's, freed with it.
pub struct Future(pub Object);

impl Drop for Future {
    fn drop(&mut self) {
        let Object { data, methods } = self.0;
        // SAFETY: a live box from Discord's allocator, let go of once.
        unsafe {
            let [drop, size, align] = methods.cast::<[usize; 3]>().read();
            if drop != 0 {
                std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void)>(drop)(data);
            }
            if size != 0 {
                (HEAP.wait().free)(data.cast(), size, align);
            }
        }
    }
}

/// A response of the API, whole.
#[repr(C)]
pub struct Answer {
    pub headers: Headers,
    pub status: u16,
    pub body: Shared,
}

/// Why a request came to nothing: what the API said, or else what went wrong.
#[repr(C)]
pub struct Failure {
    /// Whether the API gave a code, or beyond that another kind of failure.
    kind: usize,
    code: usize,
    pub message: Buffer,
    pub body: Json,
    pub status: u16,
}

/// What polling a request gives.
#[repr(C)]
pub union Polled {
    pub state: usize,
    pub answer: ManuallyDrop<Answer>,
    pub failed: ManuallyDrop<Failed>,
}

#[repr(C)]
pub struct Failed {
    state: usize,
    pub failure: Failure,
}

pub const WAITING: usize = usize::MAX - 1;
pub const FAILED: usize = usize::MAX;

const _: () = assert!(size_of::<Polled>() == 0x88);
const _: () = assert!(std::mem::offset_of!(Failed, failure) == 8);
const _: () = assert!(std::mem::offset_of!(Failure, status) == 0x70);

impl Failure {
    /// Whether this is what the API answered, with a status and a body.
    pub fn answered(&self) -> bool {
        self.kind < 2
    }
}

/// A `serde_json::Value`: its kind, unless it is an object, which starts with a
/// `Vec`'s capacity instead.
#[repr(C)]
pub struct Json([usize; 9]);

/// Discord's functions for its JSON objects.
#[derive(Clone, Copy)]
pub struct Objects {
    pub new: unsafe extern "C" fn(*mut Json) -> *mut Json,
    /// Gives where it put the value, and the value that was there.
    pub insert: unsafe extern "C" fn(
        *mut [usize; 10],
        *mut Json,
        *const Buffer,
        *const Json,
    ) -> *mut c_void,
}

const KIND: usize = 1 << (usize::BITS - 1);
/// A key and its value, then the key's hash.
#[repr(C)]
struct Entry {
    key: Buffer,
    value: Json,
    hash: usize,
}
const _: () = assert!(size_of::<Entry>() == 0x68);

impl Json {
    /// `value` in Discord's memory, for Discord's own function to drop.
    pub fn new(value: &serde_json::Value, heap: &Heap, objects: &Objects) -> Self {
        use serde_json::Value;
        let of = |kind: usize, rest: [usize; 3]| {
            let mut words = [0; 9];
            words[0] = KIND | kind;
            words[1..4].copy_from_slice(&rest);
            Self(words)
        };
        match value {
            Value::Null => of(0, [0; 3]),
            Value::Bool(value) => of(1, [usize::from(*value), 0, 0]),
            Value::Number(number) => {
                let (kind, bits) = if let Some(number) = number.as_u64() {
                    (0, number)
                } else if let Some(number) = number.as_i64() {
                    (1, number.cast_unsigned())
                } else {
                    (2, number.as_f64().unwrap_or(0.0).to_bits())
                };
                of(2, [kind, bits as usize, 0])
            }
            Value::String(text) => {
                let text = heap.text(text.as_bytes());
                of(
                    3,
                    [text.capacity, text.start.expose_provenance(), text.length],
                )
            }
            Value::Array(values) => {
                let start = heap.room::<Self>(values.len());
                for (at, value) in values.iter().enumerate() {
                    // SAFETY: the buffer has room for each.
                    unsafe { start.add(at).write(Self::new(value, heap, objects)) };
                }
                of(4, [values.len(), start.expose_provenance(), values.len()])
            }
            Value::Object(entries) => {
                let mut object = Self([0; 9]);
                // SAFETY: Discord's functions fill the object, and take the key
                // and the value over. No key comes twice, so none is replaced.
                unsafe {
                    (objects.new)(&raw mut object);
                    for (key, value) in entries {
                        let key = heap.text(key.as_bytes());
                        let value = Self::new(value, heap, objects);
                        (objects.insert)(
                            &mut [0; 10],
                            &raw mut object,
                            &raw const key,
                            &raw const value,
                        );
                    }
                }
                object
            }
        }
    }

    /// What this says.
    ///
    /// # Safety
    /// It is a live value of Discord's.
    pub unsafe fn read(&self) -> serde_json::Value {
        use serde_json::Value;
        let [kind, first, second, third, ..] = self.0;
        // SAFETY: each kind keeps what `new` writes for it, and an object starts
        // with a `Vec` of its entries.
        unsafe {
            match kind.checked_sub(KIND) {
                Some(1) => Value::Bool(first & 0xFF != 0),
                Some(2) => match first {
                    0 => Value::from(second as u64),
                    1 => Value::from(second.cast_signed() as i64),
                    _ => Value::from(f64::from_bits(second as u64)),
                },
                Some(3) => Value::String(text(second, third)),
                Some(4) => list::<Self>(second, third)
                    .iter()
                    .map(|one| one.read())
                    .collect(),
                None => list::<Entry>(first, second)
                    .iter()
                    .map(|one| (text(one.key.start.addr(), one.key.length), one.value.read()))
                    .collect(),
                _ => Value::Null,
            }
        }
    }
}

unsafe fn list<'a, T>(start: usize, length: usize) -> &'a [T] {
    if length == 0 {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(std::ptr::with_exposed_provenance(start), length) }
}

unsafe fn text(start: usize, length: usize) -> String {
    String::from_utf8_lossy(unsafe { list(start, length) }).into_owned()
}

/// `fmt(&value, &mut Formatter) -> bool`, true if it fails.
pub type ShowFn = unsafe extern "C" fn(*const Failure, *mut Formatter) -> bool;

/// A `core::fmt::Formatter` that asks for nothing special.
#[repr(C)]
pub struct Formatter {
    out: *mut String,
    methods: &'static WriteMethods,
    options: usize,
}

/// The method table of a `dyn fmt::Write`.
#[repr(C)]
struct WriteMethods {
    drop: usize,
    size: usize,
    align: usize,
    text: unsafe extern "C" fn(*mut String, *const u8, usize) -> bool,
    letter: unsafe extern "C" fn(*mut String, u32) -> bool,
    formatted: unsafe extern "C" fn(*mut String, *const c_void, *const c_void) -> bool,
}

static TO_STRING: WriteMethods = WriteMethods {
    drop: 0,
    size: size_of::<String>(),
    align: align_of::<String>(),
    text: write_text,
    letter: write_letter,
    formatted: write_formatted,
};

unsafe extern "C" fn write_text(out: *mut String, start: *const u8, length: usize) -> bool {
    // SAFETY: a `str` to add to the string being written.
    unsafe { (*out).push_str(&text(start.expose_provenance(), length)) };
    false
}

unsafe extern "C" fn write_letter(out: *mut String, letter: u32) -> bool {
    unsafe { (*out).extend(char::from_u32(letter)) };
    false
}

/// Never needed: what formats goes by the two above.
unsafe extern "C" fn write_formatted(_: *mut String, _: *const c_void, _: *const c_void) -> bool {
    true
}

/// What `failure` says of itself, as Discord puts it.
///
/// # Safety
/// `show` is Discord's own function for it.
pub unsafe fn explain(show: ShowFn, failure: &Failure) -> String {
    /// Filled with spaces, of no set width, and not aligned.
    const PLAIN: usize = 0xE000_0020;
    let mut out = String::new();
    let mut formatter = Formatter {
        out: &raw mut out,
        methods: &TO_STRING,
        options: PLAIN,
    };
    let failed = unsafe { show(failure, &raw mut formatter) };
    if failed || out.is_empty() {
        return "the request failed".into();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::{Layout, alloc, dealloc};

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
}
