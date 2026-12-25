//! JSON as Discord has it.
use super::heap::{Buffer, Heap};
use std::ffi::c_void;

/// A `serde_json::Value`: its kind, unless it is an object, which starts with a
/// `Vec`'s capacity instead.
#[repr(C)]
pub struct Json(pub(super) [usize; 9]);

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

pub(super) const KIND: usize = 1 << (usize::BITS - 1);

/// A key and its value, then the key's hash.
#[repr(C)]
pub(super) struct Entry {
    pub(in crate::api::http) key: Buffer,
    pub(in crate::api::http) value: Json,
    pub(in crate::api::http) hash: usize,
}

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

pub(super) unsafe fn list<'a, T>(start: usize, length: usize) -> &'a [T] {
    if length == 0 {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(std::ptr::with_exposed_provenance(start), length) }
}

pub(super) unsafe fn text(start: usize, length: usize) -> String {
    String::from_utf8_lossy(unsafe { list(start, length) }).into_owned()
}
