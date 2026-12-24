//! Sends requests of ours with the function every request of Discord's API client
//! goes through, so Discord itself adds the headers, waits out rate limits and
//! asks for a captcha when one is due.
//!
//! The futures it gives need the async runtime they were made for, so they are
//! polled along with Discord's gateway connection, which lives on it and is open
//! for as long as the user is online.
use super::{
    Response,
    memory::{self, FAILED, Failure, Future, HEAP, Json, Object, Objects, Polled, ShowFn, WAITING},
};
use crate::engine::find::http::{CLIENT, Calls, JSON, OPTIONS, PATH};
use std::{
    ffi::c_void,
    mem::MaybeUninit,
    sync::{
        Mutex, OnceLock, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

/// `request(&mut call) -> Box<dyn Future>`, which takes the call over.
pub type RequestFn = unsafe extern "C" fn(*mut u8) -> Object;
/// `poll(out, future, context) -> out`.
type PollFn = unsafe extern "C" fn(*mut Polled, *mut c_void, *mut c_void) -> *mut Polled;
type DropValueFn = unsafe extern "C" fn(*mut Json);
type DropResponseFn = unsafe extern "C" fn(*mut c_void);

/// Longer than most rate limits, which Discord waits out before it answers.
const TIMEOUT: Duration = Duration::from_secs(60);
/// `http::Method`'s numbers for the methods the API has.
const METHODS: [(&str, u8); 5] = [
    ("GET", 1),
    ("POST", 2),
    ("PUT", 3),
    ("DELETE", 4),
    ("PATCH", 8),
];
/// Where a future's method table has the method that polls it.
const POLL: usize = 3;

pub struct Requests {
    pub request: RequestFn,
    /// How large a call is.
    pub size: usize,
    pub options: Vec<u8>,
    pub objects: Objects,
    pub drop_value: DropValueFn,
    pub drop_response: DropResponseFn,
    pub explain: ShowFn,
}

impl Requests {
    /// # Safety
    /// `found` was located in this process, and `request` goes on to the original.
    pub unsafe fn new(found: Calls, request: usize) -> Self {
        // SAFETY: the located functions have these signatures.
        unsafe {
            Self {
                request: std::mem::transmute::<usize, RequestFn>(request),
                size: found.size,
                options: found.options,
                objects: Objects {
                    new: std::mem::transmute::<usize, unsafe extern "C" fn(*mut Json) -> *mut Json>(
                        found.object,
                    ),
                    insert: std::mem::transmute::<
                        usize,
                        unsafe extern "C" fn(
                            *mut [usize; 10],
                            *mut Json,
                            *const memory::Buffer,
                            *const Json,
                        ) -> *mut c_void,
                    >(found.insert),
                },
                drop_value: std::mem::transmute::<usize, DropValueFn>(found.drop_value),
                drop_response: std::mem::transmute::<usize, DropResponseFn>(found.drop_response),
                explain: std::mem::transmute::<usize, ShowFn>(found.explain),
            }
        }
    }
}

pub static REQUESTS: OnceLock<Requests> = OnceLock::new();
/// Discord's API client, an `Arc` that is held on to. Zero until it is first used.
static API_CLIENT: AtomicUsize = AtomicUsize::new(0);

type Done = Box<dyn FnOnce(Result<Response, String>) + Send>;

/// What a request borrows for as long as it runs.
struct Lent {
    /// The client, an `Arc` alone in its struct.
    client: usize,
    path: String,
    /// In words, as it is aligned to them.
    options: Vec<usize>,
    body: Option<Json>,
}

impl Drop for Lent {
    fn drop(&mut self) {
        if let (Some(body), Some(requests)) = (&mut self.body, REQUESTS.get()) {
            // SAFETY: made with Discord's own functions, and dropped once.
            unsafe { (requests.drop_value)(body) };
        }
    }
}

struct Job {
    /// Dropped before what it borrows.
    future: Option<Future>,
    lent: Option<Box<Lent>>,
    /// What to send, until it is.
    plan: Option<(u8, String, Option<serde_json::Value>)>,
    since: Instant,
    done: Option<Done>,
}

// SAFETY: Discord's futures and what they borrow move between its own threads.
unsafe impl Send for Job {}

static JOBS: Mutex<Vec<Job>> = Mutex::new(Vec::new());
static PENDING: AtomicUsize = AtomicUsize::new(0);

/// Notes the client that Discord makes `call` with.
///
/// # Safety
/// `call` is one Discord is about to make.
pub unsafe fn learn(call: *const u8) {
    /// More holders than an `Arc` of Discord's has.
    const MANY: usize = 1 << 32;
    // SAFETY: a call borrows its client, whose only field is the `Arc`.
    unsafe {
        let client = call.add(CLIENT).cast::<*const usize>().read_unaligned();
        if client.is_null() {
            return;
        }
        let arc = client.read();
        if arc == 0 || arc == API_CLIENT.load(Ordering::Acquire) {
            return;
        }
        let count = &*std::ptr::with_exposed_provenance::<AtomicUsize>(arc);
        if !(1..MANY).contains(&count.load(Ordering::Relaxed)) {
            return;
        }
        // Never let go of: there is a new one only when the account changes.
        count.fetch_add(1, Ordering::Relaxed);
        API_CLIENT.store(arc, Ordering::Release);
    }
}

/// Has `method` sent to `path`, and `done` given the answer on another thread.
pub fn send(method: &str, path: String, body: Option<serde_json::Value>, done: Done) {
    let number = METHODS.iter().find(|(name, _)| *name == method);
    let error = if REQUESTS.get().is_none() {
        Some("Discord's request function was not found".to_owned())
    } else if number.is_none() {
        Some(format!("{method} is not a method of the API"))
    } else if !crate::api::flux::connected() || API_CLIENT.load(Ordering::Acquire) == 0 {
        Some("Discord is not connected".to_owned())
    } else {
        None
    };
    let (Some(&(_, number)), None) = (number, &error) else {
        return finish(done, Err(error.unwrap_or_default()));
    };
    let mut jobs = JOBS.lock().unwrap_or_else(PoisonError::into_inner);
    jobs.push(Job {
        future: None,
        lent: None,
        plan: Some((number, path, body)),
        since: Instant::now(),
        done: Some(done),
    });
    PENDING.store(jobs.len(), Ordering::Release);
    drop(jobs);
    crate::api::flux::wake();
}

fn finish(done: Done, result: Result<Response, String>) {
    std::thread::spawn(move || done(result));
}

/// Takes every request of ours as far as it goes for now.
///
/// # Safety
/// `context` is a task's on the runtime that Discord's requests run on.
pub unsafe fn drive(context: *mut c_void) {
    if PENDING.load(Ordering::Acquire) == 0 {
        return;
    }
    let Some(requests) = REQUESTS.get() else {
        return;
    };
    // Taken out, so that a request sent meanwhile does not wait for the lock.
    let mut jobs = std::mem::take(&mut *JOBS.lock().unwrap_or_else(PoisonError::into_inner));
    jobs.retain_mut(|job| {
        let result = if job.since.elapsed() > TIMEOUT {
            Some(Err("the request timed out".to_owned()))
        } else {
            unsafe { advance(requests, job, context) }
        };
        let Some(result) = result else { return true };
        if let Some(done) = job.done.take() {
            finish(done, result);
        }
        false
    });
    let mut waiting = JOBS.lock().unwrap_or_else(PoisonError::into_inner);
    waiting.append(&mut jobs);
    PENDING.store(waiting.len(), Ordering::Release);
}

unsafe fn advance(
    requests: &Requests,
    job: &mut Job,
    context: *mut c_void,
) -> Option<Result<Response, String>> {
    if let Some((method, path, body)) = job.plan.take() {
        let lent = Box::new(lend(requests, path, body));
        job.future = Some(unsafe { start(requests, method, &lent) });
        job.lent = Some(lent);
    }
    let Future(future) = job.future.as_ref()?;
    let mut polled = MaybeUninit::<Polled>::zeroed();
    // SAFETY: a live future, polled on its own runtime. It fills what it is given.
    unsafe {
        let poll = future.methods.add(POLL).read();
        std::mem::transmute::<usize, PollFn>(poll)(polled.as_mut_ptr(), future.data, context);
        let polled = polled.assume_init_mut();
        match polled.state {
            WAITING => None,
            FAILED => Some(failed(requests, &mut polled.failed.failure)),
            _ => {
                let answer = &polled.answer;
                let response = Response {
                    status: answer.status,
                    headers: answer.headers.list(),
                    body: answer.body.bytes().to_vec(),
                };
                (requests.drop_response)((&raw mut *polled).cast());
                Some(Ok(response))
            }
        }
    }
}

/// What the API answered, if it did. Discord takes any status but a good one for a
/// failure.
unsafe fn failed(requests: &Requests, failure: &mut Failure) -> Result<Response, String> {
    // SAFETY: the failure is ours to read and let go of. Other kinds keep a few
    // bytes that stay allocated.
    unsafe {
        if !failure.answered() {
            return Err(memory::explain(requests.explain, failure));
        }
        let response = Response {
            status: failure.status,
            headers: Vec::new(),
            body: failure.body.read().to_string().into_bytes(),
        };
        (requests.drop_value)(&raw mut failure.body);
        failure.message.release(HEAP.wait());
        Ok(response)
    }
}

fn lend(requests: &Requests, path: String, body: Option<serde_json::Value>) -> Lent {
    let words = requests.options.chunks(size_of::<usize>()).map(|chunk| {
        let mut word = [0; size_of::<usize>()];
        word[..chunk.len()].copy_from_slice(chunk);
        usize::from_ne_bytes(word)
    });
    /// Room for options past the last that is set.
    const SPARE: usize = 32;
    Lent {
        client: API_CLIENT.load(Ordering::Acquire),
        path,
        options: words.chain([0; SPARE]).collect(),
        body: body.map(|body| Json::new(&body, HEAP.wait(), &requests.objects)),
    }
}

/// Makes the call that `lent` is for, which must outlive the future.
unsafe fn start(requests: &Requests, method: u8, lent: &Lent) -> Future {
    let mut call = vec![0_usize; requests.size.div_ceil(size_of::<usize>())];
    let start = call.as_mut_ptr().cast::<u8>();
    // SAFETY: the call is as large as Discord's own, has what a route of Discord's
    // writes, and zero for its state. Discord moves it into a box.
    unsafe {
        start.write(method);
        let place = |at: usize| start.add(at).cast::<usize>();
        place(CLIENT).write((&raw const lent.client).expose_provenance());
        place(PATH).write(lent.path.as_ptr().expose_provenance());
        place(PATH + size_of::<usize>()).write(lent.path.len());
        place(OPTIONS).write(lent.options.as_ptr().expose_provenance());
        let body = lent
            .body
            .as_ref()
            .map_or(0, |body| (&raw const *body).expose_provenance());
        place(JSON).write(body);
        Future((requests.request)(start))
    }
}
