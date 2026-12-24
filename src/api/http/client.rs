//! Sends requests of ours the way Discord sends its own.
//!
//! Each is a copy of a request Discord really sent, with another method, URL and
//! body, so everything else about it is right by construction. The futures of
//! sent requests need the async runtime they were made for, so they are polled
//! along with Discord's gateway connection, which lives on it and is open for as
//! long as the user is online.
use super::{
    Response, api_path,
    memory::{
        Answer, BYTES, Chunk, Future, HEAP, Heap, NO_BODY, Object, Request, Shared, State,
        next_chunk,
    },
};
use std::{
    ffi::c_void,
    mem::MaybeUninit,
    sync::{Mutex, OnceLock, PoisonError, atomic::AtomicUsize, atomic::Ordering},
    time::{Duration, Instant},
};

/// `send(&transport, request) -> future`, which takes the request over.
pub type SendFn = unsafe extern "C" fn(*const c_void, *mut c_void) -> Object;
/// `poll(out, future, context) -> out`.
type PollFn = unsafe extern "C" fn(*mut Answer, *mut c_void, *mut c_void) -> *mut Answer;
type DropFn = unsafe extern "C" fn(*mut Answer);

const TIMEOUT: Duration = Duration::from_secs(30);
const MOST_BODY: usize = 16 * 1024 * 1024;
/// `http::Method`'s numbers for the methods the API has.
const METHODS: [(&str, u8); 5] = [
    ("GET", 1),
    ("POST", 2),
    ("PUT", 3),
    ("DELETE", 4),
    ("PATCH", 8),
];
/// Headers that say something about one request only.
const ONE_OFF: [&str; 5] = [
    "x-audit-log-reason",
    "x-captcha-key",
    "x-context-properties",
    "x-discord-mfa-authorization",
    "x-failed-requests",
];

pub struct Client {
    pub send: SendFn,
    pub poll: usize,
    pub drop_answer: usize,
    /// The method table of the transport requests go through.
    pub transport: usize,
}

pub static CLIENT: OnceLock<Client> = OnceLock::new();

/// A request Discord sent, kept to be copied.
struct Sample {
    transport: usize,
    /// Its URL and body are not to be read: they went with the original.
    request: Box<MaybeUninit<Request>>,
    /// Where the API is, like `https://discord.com/api/v9`.
    base: String,
    super_properties: String,
}

// SAFETY: the bytes are only read, and what they point to is shared by counts
// that any thread may change.
unsafe impl Send for Sample {}

/// The last sample without a body, and the last with a JSON one.
static SAMPLES: Mutex<[Option<Sample>; 2]> = Mutex::new([None, None]);

type Done = Box<dyn FnOnce(Result<Response, String>) + Send>;

/// A whole request, not yet sent.
type Ready = Box<MaybeUninit<Request>>;

enum Stage {
    Ready(Ready, usize),
    Sent(Future),
    Reading(Box<Answer>, Object, Response),
}

struct Job {
    stage: Stage,
    since: Instant,
    done: Option<Done>,
}

// SAFETY: Discord's futures and responses move between its own threads.
unsafe impl Send for Job {}

static JOBS: Mutex<Vec<Job>> = Mutex::new(Vec::new());
static WAITING: AtomicUsize = AtomicUsize::new(0);
/// Numbers our requests, far above any number Discord gives its own.
static NEXT_ID: AtomicUsize = AtomicUsize::new(1 << 48);

/// Raises the count of an `Arc`, whose count comes first.
unsafe fn hold(arc: usize) {
    // SAFETY: forwarded from the caller, who knows the `Arc` to be alive.
    let count = unsafe { &*std::ptr::with_exposed_provenance::<AtomicUsize>(arc) };
    count.fetch_add(1, Ordering::Relaxed);
}

/// The same request in memory of its own, sharing what can be shared. Its URL
/// and body are left to be written.
///
/// # Safety
/// `request` is whole, and its headers are plain.
unsafe fn duplicate(request: &Request, heap: &Heap) -> Box<MaybeUninit<Request>> {
    /// How a request says that its redirect policy is one in an `Arc`.
    const POLICY_SHARED: usize = 2;
    let mut copy = Box::<Request>::new_uninit();
    unsafe {
        let start = copy.as_mut_ptr();
        start.copy_from_nonoverlapping(request, 1);
        (&raw mut (*start).headers).write(request.headers.copy(heap));
        if request.redirect[0] & 0xFFFF_FFFF == POLICY_SHARED {
            hold(request.redirect[1]);
        }
        hold(request.route[0]);
    }
    copy
}

/// Keeps `request`, one of Discord's own to `url`, if it is one to copy.
///
/// # Safety
/// `transport` is what Discord sends the request through.
pub unsafe fn sample(transport: *const c_void, request: &Request, url: &str) {
    let (Some(client), Some(path)) = (CLIENT.get(), api_path(url)) else {
        return;
    };
    // Analytics leave with settings of their own.
    if path.starts_with("/science") || path.starts_with("/metrics") {
        return;
    }
    // The API client names each request's route, and labels none.
    if request.route[0] == 0 || request.label[0] != 0 {
        return;
    }
    let with_body = request.body.kind == BYTES;
    if !with_body && request.body.kind != NO_BODY {
        return;
    }
    if !unsafe { request.headers.plain() } || unsafe { request.headers.credential() }.is_none() {
        return;
    }
    let listed = unsafe { request.headers.list() };
    let value = |wanted: &str| {
        listed
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.as_str())
    };
    let Some(super_properties) = value(super::SUPER_PROPERTIES) else {
        return;
    };
    if ONE_OFF.iter().any(|name| value(name).is_some())
        || with_body != value("content-type").is_some_and(|kind| kind == "application/json")
    {
        return;
    }
    let base = &url[..url.len() - path.len()];
    let mut samples = SAMPLES.lock().unwrap_or_else(PoisonError::into_inner);
    let slot = &mut samples[usize::from(with_body)];
    if let Some(known) = slot
        && known.transport == transport.addr()
        && known.base == base
        && known.super_properties == super_properties
        && unsafe { (*known.request.as_ptr()).headers.credential() == request.headers.credential() }
    {
        return;
    }
    // What a sample shares is never let go of: there is a new one only when the
    // account, the connection pool or the client's properties change.
    let copy = unsafe {
        // The transport is borrowed out of an `Arc`, past its two counts.
        let align = std::ptr::with_exposed_provenance::<[usize; 3]>(client.transport).read()[2];
        hold(transport.addr() - (2 * size_of::<usize>()).next_multiple_of(align.max(1)));
        duplicate(request, HEAP.wait())
    };
    *slot = Some(Sample {
        transport: transport.expose_provenance(),
        request: copy,
        base: base.to_owned(),
        super_properties: super_properties.to_owned(),
    });
}

pub fn super_properties() -> Option<String> {
    let samples = SAMPLES.lock().unwrap_or_else(PoisonError::into_inner);
    let sample = samples.iter().flatten().next()?;
    Some(sample.super_properties.clone())
}

/// Has `method` sent to `path`, and `done` given the answer on another thread.
pub fn send(method: &str, path: &str, body: Option<Vec<u8>>, done: Done) {
    let stage = match prepare(method, path, body) {
        Ok((request, transport)) => Stage::Ready(request, transport),
        Err(error) => return finish(done, Err(error)),
    };
    let mut jobs = JOBS.lock().unwrap_or_else(PoisonError::into_inner);
    jobs.push(Job {
        stage,
        since: Instant::now(),
        done: Some(done),
    });
    WAITING.store(jobs.len(), Ordering::Release);
    drop(jobs);
    crate::api::flux::wake();
}

/// The copy of a sample that asks for `path`, and the transport it goes through.
fn prepare(method: &str, path: &str, body: Option<Vec<u8>>) -> Result<(Ready, usize), String> {
    CLIENT.get().ok_or("Discord's HTTP client was not found")?;
    let heap = HEAP.get().ok_or("Discord's allocator was not found")?;
    let &(_, number) = METHODS
        .iter()
        .find(|(name, _)| *name == method)
        .ok_or_else(|| format!("{method} is not a method of the API"))?;
    if body.as_ref().is_some_and(|body| body.len() > MOST_BODY) {
        return Err("the body is too large".into());
    }
    if !crate::api::flux::connected() {
        return Err("Discord is not connected".into());
    }
    let samples = SAMPLES.lock().unwrap_or_else(PoisonError::into_inner);
    let sample = samples[usize::from(body.is_some())]
        .as_ref()
        .ok_or("Discord has not sent a request like this yet")?;
    // SAFETY: the sample is whole but for the URL and body written here, so the
    // copy can be dropped like any other request.
    let request = unsafe {
        let mut copy = duplicate(&*sample.request.as_ptr(), heap);
        let request = copy.as_mut_ptr();
        (&raw mut (*request).url).write(heap.text((sample.base.clone() + path).as_bytes()));
        (*request).method[0] = number;
        (*request).ids[1] = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        if let Some(body) = body {
            (&raw mut (*request).body.bytes).write(Shared::new(body));
        }
        copy
    };
    Ok((request, sample.transport))
}

fn finish(done: Done, result: Result<Response, String>) {
    std::thread::spawn(move || done(result));
}

/// Takes every request of ours as far as it goes for now.
///
/// # Safety
/// `context` is a task's on the runtime that Discord's requests run on.
pub unsafe fn drive(context: *mut c_void) {
    if WAITING.load(Ordering::Acquire) == 0 {
        return;
    }
    let Some(client) = CLIENT.get() else { return };
    // Taken out, so that a request sent meanwhile does not wait for the lock.
    let mut jobs = std::mem::take(&mut *JOBS.lock().unwrap_or_else(PoisonError::into_inner));
    jobs.retain_mut(|job| {
        let result = if job.since.elapsed() > TIMEOUT {
            Some(Err("the request timed out".to_owned()))
        } else {
            unsafe { advance(client, job, context) }
        };
        let Some(result) = result else { return true };
        if let Some(done) = job.done.take() {
            finish(done, result);
        }
        false
    });
    let mut waiting = JOBS.lock().unwrap_or_else(PoisonError::into_inner);
    waiting.append(&mut jobs);
    WAITING.store(waiting.len(), Ordering::Release);
}

unsafe fn advance(
    client: &Client,
    job: &mut Job,
    context: *mut c_void,
) -> Option<Result<Response, String>> {
    loop {
        match &mut job.stage {
            Stage::Ready(request, transport) => {
                // SAFETY: a whole request, which `send` takes over. Its bytes
                // are not looked at again.
                let future = unsafe {
                    (client.send)(
                        std::ptr::with_exposed_provenance(*transport),
                        request.as_mut_ptr().cast(),
                    )
                };
                job.stage = Stage::Sent(Future(future));
            }
            Stage::Sent(Future(future)) => {
                let mut answer = Box::new(MaybeUninit::<Answer>::zeroed());
                let answer = unsafe {
                    std::mem::transmute::<usize, PollFn>(client.poll)(
                        answer.as_mut_ptr(),
                        future.data,
                        context,
                    );
                    answer.assume_init()
                };
                match answer.state() {
                    State::Waiting => return None,
                    // What went wrong is Discord's to know; it stays allocated.
                    State::Failed => return Some(Err("the request failed".into())),
                    State::Response => {}
                }
                let response = unsafe {
                    Response {
                        status: answer.status(),
                        headers: answer.headers().list(),
                        body: Vec::new(),
                    }
                };
                let Some(body) = answer.body() else {
                    drop_answer(client, answer);
                    return Some(Err("the response has no body to read".into()));
                };
                job.stage = Stage::Reading(answer, body, response);
            }
            Stage::Reading(_, stream, response) => {
                let result = match unsafe { next_chunk(*stream, context, &mut response.body) } {
                    Chunk::Waiting => return None,
                    Chunk::Added if response.body.len() <= MOST_BODY => continue,
                    Chunk::Added => Err("the response is too large".to_owned()),
                    Chunk::Failed => Err("the response broke off".to_owned()),
                    Chunk::End => Ok(Response {
                        status: response.status,
                        headers: std::mem::take(&mut response.headers),
                        body: std::mem::take(&mut response.body),
                    }),
                };
                return Some(result);
            }
        }
    }
}

fn drop_answer(client: &Client, mut answer: Box<Answer>) {
    // SAFETY: a response Discord gave us, let go of once by its own function.
    unsafe { std::mem::transmute::<usize, DropFn>(client.drop_answer)(&raw mut *answer) };
}

impl Drop for Job {
    fn drop(&mut self) {
        let done = Stage::Ready(Box::new_uninit(), 0);
        if let Stage::Reading(answer, ..) = std::mem::replace(&mut self.stage, done)
            && let Some(client) = CLIENT.get()
        {
            drop_answer(client, answer);
        }
    }
}
