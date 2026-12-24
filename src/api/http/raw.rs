//! Discord's own request types, as its build lays them out. Adapted from Sunbird
//! (EUPL-1.2); see THIRD_PARTY.md.
use phoenix_sigs::locate::http;
use std::{
    borrow::Cow,
    ffi::c_void,
    ptr, slice, str,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicPtr, Ordering},
    },
};

pub struct Installed {
    pub send: SendFn,
    pub request: http::RequestLayout,
    pub poll: StreamedPollFn,
    /// Where a response keeps its `u16` status.
    pub status: usize,
    pub host_alloc: HostAllocFn,
    pub host_dealloc: HostDeallocFn,
}

pub static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Standard HTTP/1.x `http::header::StandardHeader` names in discriminant
/// order (`0..=80`), matching `Discord.exe`'s compiled `http` crate.
pub const STANDARD_HEADERS: [&str; 81] = [
    "accept",
    "accept-charset",
    "accept-encoding",
    "accept-language",
    "accept-ranges",
    "access-control-allow-credentials",
    "access-control-allow-headers",
    "access-control-allow-methods",
    "access-control-allow-origin",
    "access-control-expose-headers",
    "access-control-max-age",
    "access-control-request-headers",
    "access-control-request-method",
    "age",
    "allow",
    "alt-svc",
    "authorization",
    "cache-control",
    "cache-status",
    "cdn-cache-control",
    "connection",
    "content-disposition",
    "content-encoding",
    "content-language",
    "content-length",
    "content-location",
    "content-range",
    "content-security-policy",
    "content-security-policy-report-only",
    "content-type",
    "cookie",
    "dnt",
    "date",
    "etag",
    "expect",
    "expires",
    "forwarded",
    "from",
    "host",
    "if-match",
    "if-modified-since",
    "if-none-match",
    "if-range",
    "if-unmodified-since",
    "last-modified",
    "link",
    "location",
    "max-forwards",
    "origin",
    "pragma",
    "proxy-authenticate",
    "proxy-authorization",
    "public-key-pins",
    "public-key-pins-report-only",
    "range",
    "referer",
    "referrer-policy",
    "refresh",
    "retry-after",
    "sec-websocket-accept",
    "sec-websocket-extensions",
    "sec-websocket-key",
    "sec-websocket-protocol",
    "sec-websocket-version",
    "server",
    "set-cookie",
    "strict-transport-security",
    "te",
    "trailer",
    "transfer-encoding",
    "user-agent",
    "upgrade",
    "upgrade-insecure-requests",
    "vary",
    "via",
    "warning",
    "www-authenticate",
    "x-content-type-options",
    "x-dns-prefetch-control",
    "x-frame-options",
    "x-xss-protection",
];

pub const STANDARD_METHODS: [&str; 10] = [
    "OPTIONS", "GET", "POST", "PUT", "DELETE", "HEAD", "TRACE", "CONNECT", "PATCH", "QUERY",
];

#[repr(C)]
pub struct RawVec {
    pub cap: usize,
    pub ptr: *mut u8,
    pub len: usize,
}

#[repr(C)]
pub struct RawBytesVtable {
    pub clone: unsafe extern "C" fn(&AtomicPtr<()>, *const u8, usize) -> RawBytes,
    pub to_vec: unsafe extern "C" fn(*mut (), *const u8, usize) -> RawVec,
    pub to_mut: unsafe extern "C" fn(*mut (), *const u8, usize) -> RawBytesMut,
    pub is_unique: unsafe extern "C" fn(&AtomicPtr<()>) -> bool,
    pub drop: unsafe extern "C" fn(*mut (), *const u8, usize),
}

#[repr(C)]
pub struct RawBytes {
    pub vtable: *const RawBytesVtable,
    pub ptr: *const u8,
    pub len: usize,
    pub data: AtomicPtr<()>,
}

/// `http::header::map::Bucket<HeaderValue>`.
#[repr(C)]
pub struct RawHeaderBucket {
    /// `Option<Links>`, 0 for a name with one value.
    pub tag: u64,
    pub links: [u64; 2],
    pub value: RawBytes,
    /// `HeaderValue::is_sensitive` in the low byte.
    pub sensitive: u64,
    /// `Custom(Bytes)`, or a null vtable with the `StandardHeader` index as its pointer.
    pub name: RawBytes,
    /// The `u16` hash.
    pub hash: u64,
}

const _: () = assert!(size_of::<RawHeaderBucket>() == 0x68);

/// `http::HeaderMap` in the field order Discord's build uses.
#[repr(C)]
pub struct RawHeaderMap {
    /// `Danger`, 0 while green.
    pub danger: [u64; 3],
    pub entries_cap: usize,
    pub entries_ptr: *const RawHeaderBucket,
    pub entries_len: usize,
    pub extra_cap: usize,
    pub extra_ptr: *const u8,
    pub extra_len: usize,
    /// `Box<[Pos]>`, each a `u16` index then a `u16` hash.
    pub indices_ptr: *const u32,
    pub indices_len: usize,
    /// The `u16` mask.
    pub mask: u64,
}

#[repr(C)]
pub struct RawBody {
    pub tag: u64,
    pub bytes: RawBytes,
    pub _rest: [u64; 2],
}

#[repr(C)]
pub struct RawMethod {
    pub bytes: [u8; 24],
}

const _: () = assert!(
    size_of::<RawHeaderMap>() == http::HEADER_MAP_SIZE
        && size_of::<RawBody>() == http::BODY_SIZE
        && size_of::<RawVec>() == http::STRING_SIZE
        && size_of::<RawMethod>() == http::STRING_SIZE
);

/// `send`'s request, at the offsets its build keeps the fields at.
pub struct HostRequest<'a> {
    pub headers: &'a RawHeaderMap,
    pub body: &'a mut RawBody,
    pub url: &'a mut RawVec,
    pub method: &'a RawMethod,
    /// The body tags of no body and of `Bytes`, which builds number apart.
    pub empty_tag: u64,
    pub bytes_tag: u64,
}

impl HostRequest<'_> {
    /// # Safety
    ///
    /// `req` is a live request laid out as `layout` says, which
    /// `http::http_transport` checked has no overlapping fields.
    pub unsafe fn at(req: *mut c_void, layout: http::RequestLayout) -> Self {
        // SAFETY: forwarded from the caller.
        unsafe {
            Self {
                headers: &*req.cast(),
                body: &mut *req.byte_add(layout.body).cast(),
                url: &mut *req.byte_add(layout.url).cast(),
                method: &*req.byte_add(layout.method).cast(),
                empty_tag: layout.empty_tag,
                bytes_tag: layout.bytes_tag(),
            }
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawPinnedFuture {
    pub data: *mut c_void,
    pub vtable: *const c_void,
}

/// `poll`'s result on builds that stream the body: `u64::MAX` pending, 2 an
/// error, and the response otherwise, whose status sits at the offset
/// [`http::ResponseLayout::Streamed`] gives.
#[repr(C)]
pub struct StreamedResult {
    pub tag: u64,
    pub _response: [u64; 46],
    /// 1 for the boxed stream that follows.
    pub body_kind: u64,
    pub body: RawPinnedFuture,
    pub _tail: [u64; 7],
}

const _: () = assert!(
    size_of::<StreamedResult>() == http::STREAMED_RESULT_SIZE
        && std::mem::offset_of!(StreamedResult, body_kind) == http::STREAMED_BODY
);

pub type SendFn = unsafe fn(*const c_void, *mut c_void) -> RawPinnedFuture;

pub type StreamedPollFn = unsafe fn(*mut c_void, *mut c_void) -> StreamedResult;

pub type HostAllocFn = unsafe extern "C" fn(usize, usize) -> *mut u8;

pub type HostDeallocFn = unsafe extern "C" fn(*mut u8, usize, usize);

pub static OWNED_BYTES_VTABLE: RawBytesVtable = RawBytesVtable {
    clone: owned_bytes_clone,
    to_vec: owned_bytes_to_vec,
    to_mut: owned_bytes_to_mut,
    is_unique: owned_bytes_is_unique,
    drop: owned_bytes_drop,
};

pub fn make_owned_bytes(data: Vec<u8>) -> RawBytes {
    let arc = Arc::new(data);
    let ptr = arc.as_ptr();
    let len = arc.len();
    let raw = Arc::into_raw(arc).cast_mut().cast::<()>();
    RawBytes {
        vtable: &raw const OWNED_BYTES_VTABLE,
        ptr,
        len,
        data: AtomicPtr::new(raw),
    }
}

pub unsafe extern "C" fn owned_bytes_clone(
    data: &AtomicPtr<()>,
    ptr: *const u8,
    len: usize,
) -> RawBytes {
    let raw = data.load(Ordering::Relaxed);
    if !raw.is_null() {
        // SAFETY: `raw` came from `Arc::into_raw` in `make_owned_bytes`.
        unsafe { Arc::increment_strong_count(raw.cast::<Vec<u8>>()) };
    }
    RawBytes {
        vtable: &raw const OWNED_BYTES_VTABLE,
        ptr,
        len,
        data: AtomicPtr::new(raw),
    }
}

/// `size` bytes aligned to `align` from Discord's allocator.
pub fn host_alloc(size: usize, align: usize) -> Option<*mut u8> {
    INSTALLED
        .get()
        .map(|inst| inst.host_alloc)
        // SAFETY: the host's own `__rust_alloc(size, align)`.
        .map(|alloc| unsafe { alloc(size, align) })
        .filter(|ptr| !ptr.is_null())
}

/// A copy of `len` bytes at `ptr` in a `Vec` from Discord's allocator, which
/// frees it.
pub fn host_vec(ptr: *const u8, len: usize) -> RawVec {
    let dst = (len > 0 && !ptr.is_null())
        .then(|| host_alloc(len, 1))
        .flatten();
    let Some(dst) = dst else {
        return RawVec {
            cap: 0,
            ptr: ptr::dangling_mut(),
            len: 0,
        };
    };
    // SAFETY: `ptr` is valid for `len` bytes and `dst` is freshly allocated.
    unsafe { ptr::copy_nonoverlapping(ptr, dst, len) };
    RawVec {
        cap: len,
        ptr: dst,
        len,
    }
}

pub unsafe extern "C" fn owned_bytes_to_vec(data: *mut (), ptr: *const u8, len: usize) -> RawVec {
    let out = host_vec(ptr, len);
    // SAFETY: `to_vec` consumes the `Bytes` instance.
    unsafe { owned_bytes_drop(data, ptr, len) };
    out
}

/// `bytes::BytesMut`, which `into_mut` returns.
#[repr(C)]
pub struct RawBytesMut {
    pub ptr: *mut u8,
    pub len: usize,
    pub cap: usize,
    pub data: usize,
}

/// `BytesMut::from(Vec<u8>)`: a `KIND_VEC` buffer that remembers its
/// capacity's order of magnitude, as `bytes` 1.x encodes it.
pub unsafe extern "C" fn owned_bytes_to_mut(
    data: *mut (),
    ptr: *const u8,
    len: usize,
) -> RawBytesMut {
    const KIND_VEC: usize = 1;
    const ORIGINAL_CAPACITY_OFFSET: usize = 2;
    let vec = host_vec(ptr, len);
    // SAFETY: `into_mut` consumes the `Bytes` instance.
    unsafe { owned_bytes_drop(data, ptr, len) };
    let repr = (vec.cap >> 10).bit_width().min(7) as usize;
    RawBytesMut {
        ptr: vec.ptr,
        len: vec.len,
        cap: vec.cap,
        data: repr << ORIGINAL_CAPACITY_OFFSET | KIND_VEC,
    }
}

const unsafe extern "C" fn owned_bytes_is_unique(_data: &AtomicPtr<()>) -> bool {
    false
}

pub unsafe extern "C" fn owned_bytes_drop(data: *mut (), _ptr: *const u8, _len: usize) {
    if !data.is_null() {
        // SAFETY: matches the `Arc::into_raw` / `increment_strong_count` pair.
        drop(unsafe { Arc::from_raw(data.cast::<Vec<u8>>()) });
    }
}

/// # Safety
///
/// Reads a live `RawVec` (Rust `String`) owned by the host.
pub unsafe fn read_str<'a>(raw: &RawVec) -> Option<&'a str> {
    if raw.len == 0 {
        return Some("");
    }
    if raw.ptr.is_null() {
        return None;
    }
    // SAFETY: host guarantees valid UTF-8 `String` bytes.
    str::from_utf8(unsafe { slice::from_raw_parts(raw.ptr, raw.len) }).ok()
}

/// # Safety
///
/// Reads a live `RawBytes` owned by the host.
pub const unsafe fn read_bytes<'a>(raw: &RawBytes) -> &'a [u8] {
    if raw.len == 0 || raw.ptr.is_null() {
        return &[];
    }
    // SAFETY: host guarantees `raw.ptr` is valid for `raw.len` bytes.
    unsafe { slice::from_raw_parts(raw.ptr, raw.len) }
}

/// # Safety
///
/// Reads a live `http::Method` owned by the host.
pub unsafe fn read_method(raw: &RawMethod) -> Cow<'static, str> {
    let tag = raw.bytes[0];
    if let Some(&name) = STANDARD_METHODS.get(usize::from(tag)) {
        return Cow::Borrowed(name);
    }
    if tag == 10 {
        let len = usize::from(raw.bytes[16]).min(15);
        return Cow::Owned(String::from_utf8_lossy(&raw.bytes[1..=len]).into_owned());
    }
    if tag == 11 {
        let ptr = usize::from_le_bytes(raw.bytes[8..16].try_into().unwrap_or([0; 8])) as *const u8;
        let len = usize::from_le_bytes(raw.bytes[16..24].try_into().unwrap_or([0; 8]));
        if !ptr.is_null() && len <= 64 {
            // SAFETY: `ExtensionAllocated` stores a valid UTF-8 `Box<str>`.
            let bytes = unsafe { slice::from_raw_parts(ptr, len) };
            return Cow::Owned(String::from_utf8_lossy(bytes).into_owned());
        }
    }
    Cow::Borrowed("GET")
}

/// Far above any real request's or response's header count.
pub const MOST_HEADERS: usize = 256;

/// The live buckets of `map`, none past [`MOST_HEADERS`].
///
/// # Safety
///
/// `map` is a live `http::HeaderMap`.
pub unsafe fn buckets(map: &RawHeaderMap) -> impl Iterator<Item = &RawHeaderBucket> {
    let all = if map.entries_ptr.is_null() || map.entries_len > MOST_HEADERS {
        &[][..]
    } else {
        // SAFETY: `entries_ptr` holds `entries_len` initialized `RawHeaderBucket`s.
        unsafe { slice::from_raw_parts(map.entries_ptr, map.entries_len) }
    };
    // `Option<Links>` stores its discriminant in the low byte; upper bytes may
    // be padding.
    all.iter().filter(|bucket| bucket.tag & 0xFF != 2)
}

/// # Safety
///
/// Reads header `(name, value)` pairs from the host's `http::HeaderMap`.
pub unsafe fn read_headers(map: &RawHeaderMap) -> Vec<(String, String)> {
    let mut out = Vec::new();
    // SAFETY: forwarded from the caller.
    for bucket in unsafe { buckets(map) } {
        // SAFETY: forwarded from the caller.
        let Some(name) = (unsafe { header_name(bucket) }) else {
            continue;
        };
        // SAFETY: `bucket.value` is a live `HeaderValue` starting with `Bytes`.
        let val_bytes = unsafe { read_bytes(&bucket.value) };
        if let Ok(value) = str::from_utf8(val_bytes) {
            out.push((name, value.to_owned()));
        }
    }
    out
}

/// A bucket's name: a `StandardHeader` index after a null vtable, else `Custom(Bytes)`.
///
/// # Safety
///
/// `bucket` is in a live `http::HeaderMap`.
pub unsafe fn header_name(bucket: &RawHeaderBucket) -> Option<String> {
    if bucket.name.vtable.is_null() {
        return STANDARD_HEADERS
            .get((bucket.name.ptr as usize) & 0xFF)
            .map(|&name| name.to_owned());
    }
    // SAFETY: a custom name is a live `Bytes`.
    str::from_utf8(unsafe { read_bytes(&bucket.name) })
        .ok()
        .map(str::to_owned)
}

/// The request fields the hooks read.
pub struct Fields<'a> {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: &'a [u8],
}

/// # Safety
///
/// `req` is a live request laid out as `layout` says.
pub unsafe fn fields<'a>(req: *mut c_void, layout: http::RequestLayout) -> Fields<'a> {
    // SAFETY: forwarded from the caller.
    let req = unsafe { HostRequest::at(req, layout) };
    Fields {
        // SAFETY: reading live fields of `req`.
        url: unsafe { read_str(req.url) }.unwrap_or_default().to_owned(),
        method: unsafe { read_method(req.method) }.into_owned(),
        headers: unsafe { read_headers(req.headers) },
        body: if req.body.tag == req.bytes_tag {
            // SAFETY: the bytes tag is `Body::Bytes(RawBytes)`.
            unsafe { read_bytes(&req.body.bytes) }
        } else {
            &[]
        },
    }
}

/// Puts `target` in place of the request's URL. A URL shorter than `target`
/// moves to a buffer from Discord's allocator. False when that fails, and the
/// request is left as it was.
pub fn set_url(req: &mut HostRequest<'_>, target: &str) -> bool {
    if req.url.ptr.is_null() {
        return false;
    }
    if target.len() > req.url.cap {
        let Some(dealloc) = INSTALLED.get().map(|inst| inst.host_dealloc) else {
            return false;
        };
        let grown = host_vec(target.as_ptr(), target.len());
        if grown.len != target.len() {
            return false;
        }
        // SAFETY: the URL is a `String` from Discord's allocator, freed once
        // and replaced by one from the same allocator.
        unsafe { dealloc(req.url.ptr, req.url.cap, 1) };
        *req.url = grown;
    } else {
        // SAFETY: the URL's buffer holds `cap` bytes, and the old URL is no
        // longer read.
        unsafe { ptr::copy_nonoverlapping(target.as_ptr(), req.url.ptr, target.len()) };
        req.url.len = target.len();
    }
    true
}

/// Puts `body` in place of the request's own.
pub fn replace_body(req: &mut HostRequest<'_>, body: Vec<u8>) {
    if req.body.tag == req.bytes_tag && !req.body.bytes.vtable.is_null() {
        let old_vtable = req.body.bytes.vtable;
        let old_ptr = req.body.bytes.ptr;
        let old_len = req.body.bytes.len;
        let old_data = req.body.bytes.data.load(Ordering::Relaxed);
        // SAFETY: drops the old `Bytes` via its own vtable.
        unsafe { ((*old_vtable).drop)(old_data, old_ptr, old_len) };
        req.body.bytes = make_owned_bytes(body);
    } else if req.body.tag == req.empty_tag {
        req.body.tag = req.bytes_tag;
        req.body.bytes = make_owned_bytes(body);
    }
}

/// Reads a response's own `dyn Stream` body.
pub mod body_stream {
    use std::{ffi::c_void, ptr, slice, sync::atomic::Ordering};

    use super::{RawBytes, RawPinnedFuture};

    /// `Poll<Option<Result<Bytes, Error>>>`.
    #[repr(C)]
    struct Item {
        tag: u64,
        bytes: RawBytes,
    }

    const CHUNK: u64 = 0;

    const END: u64 = 2;

    const PENDING: u64 = u64::MAX;

    /// A `dyn Stream` vtable, whose methods are Rust ABI like `poll`.
    #[repr(C)]
    struct Vtable {
        _drop: usize,
        _size: usize,
        _align: usize,
        poll_next: unsafe fn(*mut c_void, *mut c_void) -> Item,
    }

    /// Appends a chunk's bytes to `into` and drops the chunk.
    fn take_chunk(item: &Item, into: &mut Vec<u8>) {
        let bytes = &item.bytes;
        if bytes.len > 0 && !bytes.ptr.is_null() {
            // SAFETY: a chunk's `Bytes` holds `len` bytes at `ptr`.
            into.extend_from_slice(unsafe { slice::from_raw_parts(bytes.ptr, bytes.len) });
        }
        // SAFETY: the chunk is ours to drop, once, through its own vtable.
        unsafe { ((*bytes.vtable).drop)(bytes.data.load(Ordering::Relaxed), bytes.ptr, bytes.len) };
    }

    pub enum Next {
        Pending,
        Chunk,
        End,
        /// The stream's error, the four words its item held, for the caller to drop.
        Failed([usize; 4]),
    }

    /// Polls Discord's body `stream` once, appending a chunk to `body`.
    ///
    /// # Safety
    ///
    /// `stream` is a live boxed `dyn Stream` of Discord's body chunks, polled with `cx` on a
    /// thread in Discord's runtime.
    pub unsafe fn poll_inner(stream: RawPinnedFuture, cx: *mut c_void, body: &mut Vec<u8>) -> Next {
        // SAFETY: Discord's own body stream, whose vtable has this layout.
        let vtable = unsafe { &*stream.vtable.cast::<Vtable>() };
        // SAFETY: forwarded from the caller.
        let item = unsafe { (vtable.poll_next)(stream.data, cx) };
        match item.tag {
            CHUNK => {
                take_chunk(&item, body);
                Next::Chunk
            }
            END => Next::End,
            PENDING => Next::Pending,
            // SAFETY: an error item keeps its error where a chunk keeps its `Bytes`.
            _ => Next::Failed(unsafe { ptr::from_ref(&item.bytes).cast::<[usize; 4]>().read() }),
        }
    }
}
