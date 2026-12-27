//! Discord's shared text.
use std::{
    collections::BTreeSet,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering, fence},
    },
};

#[repr(C)]
pub struct SharedString {
    pub(crate) tag: u8,
    pub(crate) padding: [u8; 7],
    pub(crate) text: *const u8,
    pub(crate) len: usize,
}

impl SharedString {
    /// What this says.
    ///
    /// # Safety
    /// It is a live one of Discord's.
    pub(crate) unsafe fn read(&self) -> String {
        /// The two counts ahead of what an `Arc` shares.
        const COUNTS: usize = 16;
        let start = match self.tag {
            0..=0x17 => (&raw const *self).cast::<u8>().wrapping_add(1),
            0x18 => self.text,
            _ => self.text.wrapping_add(COUNTS),
        };
        let length = match self.tag {
            0..=0x17 => self.tag.into(),
            _ => self.len,
        };
        // SAFETY: its tag is how long a short one is, or tells where a long one is.
        let bytes = unsafe { std::slice::from_raw_parts(start, length) };
        String::from_utf8_lossy(bytes).into_owned()
    }

    /// Lets go of it, with `free` for what nobody else has.
    ///
    /// # Safety
    /// It is a live one of Discord's, and not used after. `free` takes where the pointer to
    /// what is shared is.
    pub(crate) unsafe fn release(&mut self, free: impl FnOnce(*mut *const u8)) {
        const SHARED: u8 = 0x19;
        if self.tag < SHARED {
            return;
        }
        // SAFETY: the first of the two counts of an `Arc`.
        let count = unsafe { &*self.text.cast::<AtomicUsize>() };
        if count.fetch_sub(1, Ordering::Release) == 1 {
            fence(Ordering::Acquire);
            free(&raw mut self.text);
        }
    }

    pub const fn new(text: &'static str) -> Self {
        Self {
            tag: 0x18,
            padding: [0; 7],
            text: text.as_ptr(),
            len: text.len(),
        }
    }
}

/// `text`, kept for good: elements read their text at any time. Every text is kept
/// once.
pub fn keep(text: &str) -> &'static str {
    static KEPT: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = kept.get(text) {
        return known;
    }
    let new = &*Box::leak(text.to_owned().into_boxed_str());
    kept.insert(new);
    new
}
