//! Hooks this test program's own functions.
use super::{call, entry, os::protection, words};
use std::{arch::naked_asm, hint::black_box};

type Unary = extern "C" fn(u64) -> u64;

static ADDEND: u64 = 1000;

/// The register that a function's one argument comes in.
#[cfg(not(target_os = "windows"))]
macro_rules! argument {
    () => {
        "rdi"
    };
}
#[cfg(target_os = "windows")]
macro_rules! argument {
    () => {
        "rcx"
    };
}

/// Starts with a rip-relative load.
#[unsafe(naked)]
extern "C" fn loads(_: u64) -> u64 {
    naked_asm!("mov rax, [rip + {0}]", concat!("add rax, ", argument!()), "ret", sym ADDEND)
}

/// Starts with a short branch out of the overwritten bytes.
#[unsafe(naked)]
extern "C" fn branches(_: u64) -> u64 {
    naked_asm!(
        concat!("test ", argument!(), ", ", argument!()),
        "jz 2f",
        concat!("mov rax, ", argument!()),
        "ret",
        "2:",
        "mov eax, 7",
        "ret"
    )
}

#[cfg(not(target_os = "windows"))]
#[unsafe(naked)]
extern "C" fn calls_loads(_: u64) -> u64 {
    naked_asm!("push rax", "call {0}", "pop rcx", "ret", sym loads)
}

/// On Windows a caller leaves room on the stack for what it calls to keep its
/// arguments in.
#[cfg(target_os = "windows")]
#[unsafe(naked)]
extern "C" fn calls_loads(_: u64) -> u64 {
    naked_asm!("sub rsp, 40", "call {0}", "add rsp, 40", "ret", sym loads)
}

/// How long what `calls_loads` does before its call is.
const BEFORE_CALL: usize = if cfg!(target_os = "windows") { 4 } else { 1 };

static ORIGINAL: [std::sync::OnceLock<usize>; 3] = [const { std::sync::OnceLock::new() }; 3];

extern "C" fn detour<const SLOT: usize>(x: u64) -> u64 {
    original(*ORIGINAL[SLOT].get().unwrap())(x) * 2
}

fn original(at: usize) -> Unary {
    // SAFETY: what hooking returned, a function of this signature.
    unsafe { std::mem::transmute::<usize, Unary>(at) }
}

#[test]
fn hooks_entries_and_calls() {
    let run = |function: Unary, x| black_box(function)(x);
    // The call first, while what it calls is untouched.
    let site = calls_loads as *const () as usize + BEFORE_CALL;
    // SAFETY: the test's own functions, which only this test runs.
    unsafe {
        ORIGINAL[2]
            .set(call(site, detour::<2> as *const () as usize).unwrap())
            .unwrap();
        assert_eq!(run(calls_loads, 1), 2002);
        assert_eq!(run(loads, 1), 1001);
        for (slot, function, hook) in [
            (0, loads as Unary, detour::<0> as Unary),
            (1, branches, detour::<1>),
        ] {
            ORIGINAL[slot]
                .set(entry(function as usize, hook as usize).unwrap())
                .unwrap();
        }
    }
    assert_eq!(run(loads, 1), 2002);
    assert_eq!(run(branches, 5), 10);
    assert_eq!(run(branches, 0), 14);
    assert_eq!(original(*ORIGINAL[0].get().unwrap())(2), 1002);
}

#[test]
fn swaps_words_and_restores_protection() {
    static TABLE: [usize; 2] = [1, 2];
    let at = (&raw const TABLE).addr() + 8;
    let before = protection(at).unwrap();
    // SAFETY: a word only this test reads.
    unsafe { words(&[(at, 9)]).unwrap() };
    assert_eq!(unsafe { std::ptr::read_volatile(at as *const usize) }, 9);
    assert_eq!(protection(at).unwrap(), before);
}

#[test]
fn refuses_what_is_not_a_call() {
    // SAFETY: refused before anything is written.
    assert!(unsafe { call(loads as *const () as usize, 0) }.is_err());
}
