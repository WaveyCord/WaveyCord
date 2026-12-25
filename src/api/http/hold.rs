//! Holds one of Discord's requests back until a plugin has decided on it. Discord
//! gets a future of ours for it, which waits, then sends the request and gives the
//! answer of the real one.
use super::{
    Action, SEND, apply,
    memory::{HEAP, Object, Request},
};
use std::{
    ffi::c_void,
    mem::MaybeUninit,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, PoisonError},
    task::Waker,
};

/// `poll(out, future, context) -> out`.
type PollFn = unsafe extern "C" fn(*mut usize, *mut c_void, *mut c_void) -> *mut usize;

/// The method table of a boxed future.
#[repr(C)]
struct Methods {
    drop: unsafe extern "C" fn(*mut c_void),
    size: usize,
    align: usize,
    poll: PollFn,
}

static METHODS: Methods = Methods {
    drop: drop_held,
    size: size_of::<Held>(),
    align: align_of::<Held>(),
    poll,
};

/// What the answer to a request that is still waiting starts with.
const WAITING: usize = usize::MAX;

#[derive(Default)]
struct Decision {
    made: Option<Action>,
    waker: Option<Waker>,
}

struct Held {
    transport: *const c_void,
    /// Moved out of here once it is sent. One that never is stays allocated.
    request: MaybeUninit<Request>,
    url: String,
    decision: Arc<Mutex<Decision>>,
    sent: Option<Object>,
}

/// Takes `live` over, and has `decide` run. `None` if Discord's allocator is not
/// known, with nothing taken.
///
/// # Safety
/// `transport` outlives what Discord does with the future, as for its own.
pub unsafe fn hold(
    transport: *const c_void,
    live: *mut Request,
    url: String,
    decide: Box<dyn FnOnce() -> Action + Send>,
) -> Option<Object> {
    let heap = HEAP.get()?;
    let decision = Arc::new(Mutex::new(Decision::default()));
    let theirs = decision.clone();
    std::thread::spawn(move || {
        let action = catch_unwind(AssertUnwindSafe(decide)).unwrap_or(Action::Pass);
        let waker = {
            let mut decision = theirs.lock().unwrap_or_else(PoisonError::into_inner);
            decision.made = Some(action);
            decision.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    });
    // SAFETY: the request is whole, and Discord gives it up. The box comes from the
    // allocator that Discord frees it with.
    unsafe {
        let held = heap.room::<Held>(1);
        held.write(Held {
            transport,
            request: MaybeUninit::new(live.read()),
            url,
            decision,
            sent: None,
        });
        Some(Object {
            data: held.cast(),
            methods: (&raw const METHODS).cast(),
        })
    }
}

unsafe extern "C" fn poll(out: *mut usize, held: *mut c_void, context: *mut c_void) -> *mut usize {
    // SAFETY: Discord polls the box that `hold` made, one thread at a time.
    unsafe {
        let held = &mut *held.cast::<Held>();
        if held.sent.is_none() {
            let made = {
                let mut decision = held.decision.lock().unwrap_or_else(PoisonError::into_inner);
                if decision.made.is_none() {
                    // A `Context` opens with its waker's address.
                    decision.waker = Some((**context.cast::<*const Waker>()).clone());
                }
                decision.made.take()
            };
            let Some(action) = made else {
                out.write(WAITING);
                return out;
            };
            let request = held.request.as_mut_ptr();
            let _ = catch_unwind(AssertUnwindSafe(|| apply(action, &held.url, &mut *request)));
            held.sent = Some(SEND.wait()(held.transport, request.cast()));
        }
        let Some(Object { data, methods }) = held.sent else {
            return out;
        };
        let poll = methods.cast::<Methods>();
        ((*poll).poll)(out, data, context)
    }
}

unsafe extern "C" fn drop_held(held: *mut c_void) {
    // SAFETY: dropped once, before Discord frees the box.
    unsafe {
        let held = held.cast::<Held>().read();
        if let Some(sent) = held.sent {
            drop(super::memory::Future(sent));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::memory::Heap;
    use super::*;
    use std::{
        alloc::{Layout, alloc, dealloc},
        sync::{
            atomic::{AtomicUsize, Ordering},
            mpsc,
        },
        task::Wake,
    };

    unsafe extern "C" fn take(size: usize, align: usize) -> *mut u8 {
        unsafe { alloc(Layout::from_size_align(size, align).unwrap()) }
    }

    unsafe extern "C" fn free(at: *mut u8, size: usize, align: usize) {
        unsafe { dealloc(at, Layout::from_size_align(size, align).unwrap()) }
    }

    static SENT: AtomicUsize = AtomicUsize::new(0);
    static DROPPED: AtomicUsize = AtomicUsize::new(0);
    const ANSWER: usize = 0x1234;

    unsafe extern "C" fn answers(out: *mut usize, _: *mut c_void, _: *mut c_void) -> *mut usize {
        unsafe { out.write(ANSWER) };
        out
    }

    unsafe extern "C" fn dropped(_: *mut c_void) {
        DROPPED.fetch_add(1, Ordering::SeqCst);
    }

    static THEIRS: Methods = Methods {
        drop: dropped,
        size: 8,
        align: 8,
        poll: answers,
    };

    unsafe extern "C" fn send(_: *const c_void, _: *mut c_void) -> Object {
        SENT.fetch_add(1, Ordering::SeqCst);
        Object {
            data: unsafe { take(8, 8) }.cast(),
            methods: (&raw const THEIRS).cast(),
        }
    }

    struct Woken(AtomicUsize);
    impl Wake for Woken {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn a_request_leaves_once_it_is_decided_on() {
        let _ = HEAP.set(Heap { alloc: take, free });
        let _ = SEND.set(send);
        let (decide, decided) = mpsc::channel::<()>();
        let woken = Arc::new(Woken(AtomicUsize::new(0)));
        let waker = Waker::from(woken.clone());
        let mut context = &raw const waker;
        let mut request = MaybeUninit::<Request>::zeroed();
        let mut out = 0;
        // SAFETY: as Discord does it, with a request that nothing looks into.
        unsafe {
            let wait = Box::new(move || {
                decided.recv().unwrap();
                Action::Pass
            });
            let held = hold(std::ptr::null(), request.as_mut_ptr(), String::new(), wait).unwrap();
            let poll = held.methods.cast::<Methods>();
            let mut ask = || {
                ((*poll).poll)(&raw mut out, held.data, (&raw mut context).cast());
                out
            };
            assert_eq!(ask(), WAITING);
            assert_eq!(SENT.load(Ordering::SeqCst), 0);
            decide.send(()).unwrap();
            while woken.0.load(Ordering::SeqCst) == 0 {
                std::thread::yield_now();
            }
            assert_eq!(ask(), ANSWER);
            assert_eq!(ask(), ANSWER);
            assert_eq!(SENT.load(Ordering::SeqCst), 1);
            drop(super::super::memory::Future(held));
        }
        assert_eq!(DROPPED.load(Ordering::SeqCst), 1);
    }
}
