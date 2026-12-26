//! Functions of Discord's, by what they take, and where they are kept.
use std::sync::OnceLock;

/// A kind of function of Discord's.
///
/// # Safety
/// Only functions are one.
pub unsafe trait Function: Copy + Send + Sync + 'static {
    /// How many arguments are on the stack: those past the first six that are no `f32`.
    const ON_STACK: i64;

    /// # Safety
    /// There is such a function at `address`.
    unsafe fn at(address: usize) -> Self;
}

/// Something that a function takes.
pub trait Argument {
    const FLOAT: bool = false;
}

impl<T> Argument for *const T {}
impl<T> Argument for *mut T {}
impl Argument for usize {}
impl Argument for u64 {}
impl Argument for u32 {}
impl Argument for u8 {}
impl Argument for bool {}
impl Argument for f32 {
    const FLOAT: bool = true;
}

macro_rules! functions {
    ($($name:ident)*) => {
        // SAFETY: this is a function.
        unsafe impl<Out: 'static, $($name: Argument + 'static),*> Function
            for unsafe extern "C" fn($($name),*) -> Out
        {
            const ON_STACK: i64 = {
                let words = 0 $(+ if $name::FLOAT { 0 } else { 1 })*;
                if words > 6 { words - 6 } else { 0 }
            };

            unsafe fn at(address: usize) -> Self {
                // SAFETY: as for this function.
                unsafe { std::mem::transmute::<usize, Self>(address) }
            }
        }
    };
}

macro_rules! up_to {
    ($first:ident $($rest:ident)*) => {
        functions!($first $($rest)*);
        up_to!($($rest)*);
    };
    () => {
        functions!();
    };
}

up_to!(A B C D E F G H I J K L M N O P);

/// Where a function of Discord's is kept.
pub trait Slot: Sync {
    /// # Safety
    /// There is a function of its kind at `address`.
    unsafe fn keep(&self, address: usize);
    fn on_stack(&self) -> i64;
}

impl<F: Function> Slot for OnceLock<F> {
    unsafe fn keep(&self, address: usize) {
        // SAFETY: as for this function.
        let _ = self.set(unsafe { F::at(address) });
    }

    fn on_stack(&self) -> i64 {
        F::ON_STACK
    }
}
