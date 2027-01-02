//! Typed handles and ABI metadata for functions inside Discord's binary.
use std::sync::OnceLock;

/// A callable function inside Discord's binary with statically known SysV x86-64 ABI arity.
///
/// # Safety
/// Only `unsafe extern "C" fn(...) -> _` pointer types implement this trait.
pub unsafe trait Function: Copy + Send + Sync + 'static {
    /// Number of integer/pointer argument registers (0..=6: rdi, rsi, rdx, rcx, r8, r9).
    const INT_REGS: u8;
    /// Number of 8-byte arguments passed on the stack (past the first six integer arguments).
    const ON_STACK: i64;

    /// Converts a raw code address into this function pointer type.
    ///
    /// # Safety
    /// `address` must point to a valid entry point whose ABI matches `Self`.
    unsafe fn at(address: usize) -> Self;
}

/// Converts a raw code address into a typed [`Function`] pointer.
///
/// Prefer this over raw `std::mem::transmute` so the target type is statically constrained
/// to a valid `unsafe extern "C" fn` signature.
///
/// # Safety
/// `address` must point to a valid function entry whose ABI matches `F`.
#[inline]
pub unsafe fn fn_at<F: Function>(address: usize) -> F {
    // SAFETY: upheld by caller.
    unsafe { F::at(address) }
}

/// A typed, thread-safe cell holding a resolved Discord function pointer or hook trampoline.
pub struct Symbol<F: Function>(OnceLock<F>);

impl<F: Function> Symbol<F> {
    pub const fn new() -> Self {
        Self(OnceLock::new())
    }

    #[inline]
    pub fn get(&self) -> Option<F> {
        self.0.get().copied()
    }

    #[inline]
    pub fn wait(&self) -> F {
        *self.0.wait()
    }

    /// Stores a function pointer from a raw code address.
    ///
    /// # Safety
    /// `address` must point to a valid function whose ABI matches `F`.
    #[inline]
    pub unsafe fn bind(&self, address: usize) {
        // SAFETY: upheld by caller.
        let _ = self.0.set(unsafe { F::at(address) });
    }
}

impl<F: Function> Default for Symbol<F> {
    fn default() -> Self {
        Self::new()
    }
}

/// Something that a function takes as a parameter in the SysV x86-64 ABI.
pub trait Argument {
    const FLOAT: bool = false;
    /// Number of 8-byte integer/pointer slots consumed (0 for floats).
    const INT_WORDS: i64 = if Self::FLOAT { 0 } else { 1 };
}

impl<T> Argument for *const T {}
impl<T> Argument for *mut T {}
impl Argument for usize {}
impl Argument for isize {}
impl Argument for u64 {}
impl Argument for i64 {}
impl Argument for u32 {}
impl Argument for i32 {}
impl Argument for u16 {}
impl Argument for i16 {}
impl Argument for u8 {}
impl Argument for i8 {}
impl Argument for bool {}
impl Argument for f32 {
    const FLOAT: bool = true;
}
impl Argument for f64 {
    const FLOAT: bool = true;
}

macro_rules! functions {
    ($($name:ident)*) => {
        // SAFETY: this is an `unsafe extern "C" fn` pointer.
        unsafe impl<Out: 'static, $($name: Argument + 'static),*> Function
            for unsafe extern "C" fn($($name),*) -> Out
        {
            const INT_REGS: u8 = {
                let words = 0 $(+ $name::INT_WORDS)*;
                if words > 6 { 6 } else { words as u8 }
            };

            const ON_STACK: i64 = {
                let words = 0 $(+ $name::INT_WORDS)*;
                if words > 6 { words - 6 } else { 0 }
            };

            #[inline]
            unsafe fn at(address: usize) -> Self {
                // SAFETY: `Self` is a function pointer with the same representation as `usize`.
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

up_to!(A B C D E F G H I J K L M N O P Q R);

/// Where a function of Discord's is kept (type-erased for patch tables).
pub trait Slot: Sync {
    /// # Safety
    /// There is a function of its kind at `address`.
    unsafe fn keep(&self, address: usize);
    fn on_stack(&self) -> i64;
    fn int_regs(&self) -> u8;
}

/// Marker linking a concrete [`Slot`] storage type to its [`Function`] type `F`.
pub trait FunctionSlot<F: Function>: Slot {}

impl<F: Function> Slot for OnceLock<F> {
    unsafe fn keep(&self, address: usize) {
        // SAFETY: as for this function.
        let _ = self.set(unsafe { F::at(address) });
    }

    fn on_stack(&self) -> i64 {
        F::ON_STACK
    }

    fn int_regs(&self) -> u8 {
        F::INT_REGS
    }
}

impl<F: Function> FunctionSlot<F> for OnceLock<F> {}

impl<F: Function> Slot for Symbol<F> {
    unsafe fn keep(&self, address: usize) {
        // SAFETY: as for this function.
        unsafe { self.bind(address) };
    }

    fn on_stack(&self) -> i64 {
        F::ON_STACK
    }

    fn int_regs(&self) -> u8 {
        F::INT_REGS
    }
}

impl<F: Function> FunctionSlot<F> for Symbol<F> {}
