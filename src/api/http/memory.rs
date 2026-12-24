//! How this build of Discord keeps requests and responses in memory.
use std::{
    ffi::c_void,
    mem::MaybeUninit,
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
        if old.capacity > 0 {
            unsafe { (heap.free)(old.start, old.capacity, 1) };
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

    pub unsafe fn share(&self) -> Self {
        unsafe { ((*self.methods).clone)(&self.owner, self.start, self.length) }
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
const _: () = assert!(size_of::<Answer>() == 456);

const SLOT: usize = 4;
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
const AUTHORIZATION: usize = 16;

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

    /// The bytes of the account's token, only ever compared.
    pub unsafe fn credential(&self) -> Option<&[u8]> {
        unsafe { self.entries() }
            .iter()
            .find(|header| {
                header.name.methods.is_null() && header.name.start.addr() & 0xFF == AUTHORIZATION
            })
            .map(|header| unsafe { header.value.bytes() })
    }

    /// Whether [`Self::copy`] can copy these.
    pub unsafe fn plain(&self) -> bool {
        self.danger[0] == 0
            && self.more[2] == 0
            && (1..=MOST_HEADERS).contains(&self.length)
            && unsafe { self.entries() }
                .iter()
                .all(|header| header.links[0] & 0xFF == 0)
    }

    /// The same headers in memory of their own, for Discord to take over.
    pub unsafe fn copy(&self, heap: &Heap) -> Self {
        unsafe {
            let entries = (heap.alloc)(self.length * size_of::<Header>(), align_of::<Header>())
                .cast::<c_void>()
                .cast::<Header>();
            if entries.is_null() {
                std::process::abort();
            }
            for (at, header) in self.entries().iter().enumerate() {
                let name = if header.name.methods.is_null() {
                    std::ptr::read(&raw const header.name)
                } else {
                    header.name.share()
                };
                entries.add(at).write(Header {
                    links: header.links,
                    value: header.value.share(),
                    sensitive: header.sensitive,
                    name,
                    hash: header.hash,
                });
            }
            let slots = std::slice::from_raw_parts(self.slots, self.slot_count * SLOT);
            Self {
                danger: self.danger,
                capacity: self.length,
                entries,
                length: self.length,
                more: [0, align_of::<usize>(), 0],
                // A slot is two `u16`s.
                slots: heap.copy(slots, align_of::<u16>()),
                slot_count: self.slot_count,
                mask: self.mask,
            }
        }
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

/// Where a method table keeps the first method after drop, size and alignment.
const FIRST_METHOD: usize = 3;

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

/// What polling a sent request gives: nothing yet, an error, or a response.
#[repr(C)]
pub struct Answer {
    state: usize,
    words: [usize; 34],
    headers: Headers,
    body_kind: usize,
    body: Object,
    rest: [usize; 6],
    status: u16,
}

const _: () = {
    use crate::engine::find::http;
    assert!(std::mem::offset_of!(Answer, headers) as u64 == http::HEADERS);
    assert!(std::mem::offset_of!(Answer, body_kind) as u64 == http::STREAM);
    assert!(std::mem::offset_of!(Answer, status) as u64 == http::STATUS);
};

pub enum State {
    Waiting,
    Failed,
    Response,
}

impl Answer {
    pub fn state(&self) -> State {
        match self.state {
            usize::MAX => State::Waiting,
            2 => State::Failed,
            _ => State::Response,
        }
    }

    /// The response's body, a stream of chunks, unless it is of another kind.
    pub fn body(&self) -> Option<Object> {
        (self.body_kind == 1 && !self.body.data.is_null() && !self.body.methods.is_null())
            .then_some(self.body)
    }

    /// Of a response.
    pub fn status(&self) -> u16 {
        self.status
    }

    /// Of a response.
    pub fn headers(&self) -> &Headers {
        &self.headers
    }
}

pub enum Chunk {
    Waiting,
    Added,
    End,
    Failed,
}

/// Adds the next chunk of `stream` to `body`.
///
/// # Safety
/// `stream` is a live body and `context` the one its task is polled with.
pub unsafe fn next_chunk(stream: Object, context: *mut c_void, body: &mut Vec<u8>) -> Chunk {
    #[repr(C)]
    struct Next {
        state: usize,
        chunk: Shared,
    }
    type PollFn = unsafe extern "C" fn(*mut Next, *mut c_void, *mut c_void) -> *mut Next;
    let mut next = MaybeUninit::<Next>::uninit();
    unsafe {
        let poll = stream.methods.add(FIRST_METHOD).read();
        std::mem::transmute::<usize, PollFn>(poll)(next.as_mut_ptr(), stream.data, context);
        let next = next.as_ptr();
        match (*next).state {
            0 => {
                body.extend_from_slice((*next).chunk.bytes());
                (*next).chunk.release();
                Chunk::Added
            }
            2 => Chunk::End,
            usize::MAX => Chunk::Waiting,
            _ => Chunk::Failed,
        }
    }
}
