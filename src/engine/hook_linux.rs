//! x86-64 Linux: a near jump over a function's first instructions, which run
//! relocated in a trampoline; a new target for one call; new words in a table.
use iced_x86::{
    BlockEncoder, BlockEncoderOptions, Code, Decoder, DecoderOptions, FlowControl, Instruction,
    InstructionBlock,
};
use std::ffi::c_void;

const PAGE: usize = 0x1000;
/// `jmp rel32` and `call rel32`.
const NEAR: usize = 5;
/// How far from its target a page is looked for, so that both the jump to it
/// and its copies of rip-relative operands stay in reach.
const REACH: usize = 1 << 30;
const STEP: usize = 1 << 20;
/// `jmp [rip+0]`, followed by where to.
const FAR_JUMP: [u8; 6] = [0xFF, 0x25, 0, 0, 0, 0];
const READ_EXECUTE: i32 = libc::PROT_READ | libc::PROT_EXEC;

fn far_jump(to: usize) -> [u8; 14] {
    let mut code = [0; 14];
    code[..6].copy_from_slice(&FAR_JUMP);
    code[6..].copy_from_slice(&to.to_le_bytes());
    code
}

fn distance(from: usize, to: usize) -> Result<[u8; 4], String> {
    i32::try_from((to as isize).wrapping_sub(from as isize))
        .map(i32::to_le_bytes)
        .map_err(|_| "out of a near jump's reach".into())
}

/// A writable page near `target`, to be sealed with [`seal`].
fn page_near(target: usize) -> Result<usize, String> {
    let page = target & !(PAGE - 1);
    for step in (STEP..REACH).step_by(STEP) {
        for hint in [page.checked_sub(step), page.checked_add(step)] {
            let Some(hint) = hint else { continue };
            // SAFETY: asks for an unused page, and replaces no mapping.
            let got = unsafe {
                libc::mmap(
                    hint as *mut c_void,
                    PAGE,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_FIXED_NOREPLACE,
                    -1,
                    0,
                )
            };
            if got != libc::MAP_FAILED {
                return Ok(got.expose_provenance());
            }
        }
    }
    Err("no free memory near the target".into())
}

fn seal(page: usize) -> Result<(), String> {
    protect(page, PAGE, READ_EXECUTE)
}

fn protect(start: usize, length: usize, protection: i32) -> Result<(), String> {
    // SAFETY: changes only how mapped pages may be used.
    let failed = unsafe { libc::mprotect(start as *mut c_void, length, protection) } != 0;
    if failed {
        return Err(format!(
            "memory protection: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

/// How the page at `addr` may be used now.
fn protection(addr: usize) -> Result<i32, String> {
    let maps = std::fs::read_to_string("/proc/self/maps").map_err(|error| error.to_string())?;
    maps.lines()
        .find_map(|line| {
            let mut fields = line.split_ascii_whitespace();
            let (start, end) = fields.next()?.split_once('-')?;
            let start = usize::from_str_radix(start, 16).ok()?;
            let end = usize::from_str_radix(end, 16).ok()?;
            let flags = fields.next()?.as_bytes();
            (start..end).contains(&addr).then(|| {
                [libc::PROT_READ, libc::PROT_WRITE, libc::PROT_EXEC]
                    .into_iter()
                    .zip(flags)
                    .filter(|&(_, &flag)| flag != b'-')
                    .fold(0, |all, (bit, _)| all | bit)
            })
        })
        .ok_or_else(|| format!("{addr:#x} is not mapped"))
}

/// Writes over mapped memory, then gives its pages their protection back.
///
/// # Safety
/// `addr` is memory of this program that nothing is using.
unsafe fn overwrite(addr: usize, bytes: &[u8]) -> Result<(), String> {
    let before = protection(addr)?;
    if protection(addr + bytes.len() - 1)? != before {
        return Err("a write spans differently protected pages".into());
    }
    let start = addr & !(PAGE - 1);
    let length = addr + bytes.len() - start;
    protect(start, length, before | libc::PROT_WRITE)?;
    // SAFETY: just made writable; forwarded from the caller.
    unsafe { (addr as *mut u8).copy_from_nonoverlapping(bytes.as_ptr(), bytes.len()) };
    protect(start, length, before)
}

/// The instructions that a near jump at `target` overwrites, and their length.
///
/// # Safety
/// `target` starts a function.
unsafe fn prologue(target: usize) -> Result<(Vec<Instruction>, usize), String> {
    // SAFETY: the longest run that can be needed, within the function's pages.
    let bytes = unsafe { std::slice::from_raw_parts(target as *const u8, NEAR + 15) };
    let mut decoder = Decoder::with_ip(64, bytes, target as u64, DecoderOptions::NONE);
    let mut taken = Vec::new();
    let mut length = 0;
    while length < NEAR {
        let instruction = decoder.decode();
        match instruction.flow_control() {
            FlowControl::Next | FlowControl::ConditionalBranch => {}
            // Fine only as the last thing overwritten.
            FlowControl::UnconditionalBranch | FlowControl::Return
                if length + instruction.len() >= NEAR => {}
            // A relocated call would return into the trampoline, which the
            // unwinder knows nothing of.
            _ => return Err(format!("{target:#x} can't be hooked: its start branches")),
        }
        if instruction.code() == Code::INVALID {
            return Err(format!("{target:#x} does not start with code"));
        }
        length += instruction.len();
        taken.push(instruction);
    }
    Ok((taken, length))
}

/// Sends every call of the function at `target` to `detour`, and returns what
/// now runs the function itself.
///
/// # Safety
/// `target` starts a function of the same ABI as `detour`, at least 5 bytes
/// long, that no jump enters past its first byte within those, and that no
/// thread is running.
pub unsafe fn entry(target: usize, detour: usize) -> Result<usize, String> {
    let (mut taken, length) = unsafe { prologue(target)? };
    let back = Instruction::with_branch(Code::Jmp_rel32_64, (target + length) as u64)
        .map_err(|error| error.to_string())?;
    taken.push(back);
    // The page holds the jump to the detour, then the trampoline.
    let page = page_near(target)?;
    let trampoline = page + 16;
    let code = BlockEncoder::encode(
        64,
        InstructionBlock::new(&taken, trampoline as u64),
        BlockEncoderOptions::NONE,
    )
    .map_err(|error| format!("{target:#x} can't be relocated: {error}"))?
    .code_buffer;
    let jump = far_jump(detour);
    // SAFETY: a fresh writable page, far longer than both.
    unsafe {
        (page as *mut u8).copy_from_nonoverlapping(jump.as_ptr(), jump.len());
        (trampoline as *mut u8).copy_from_nonoverlapping(code.as_ptr(), code.len());
    }
    seal(page)?;
    let mut patch = vec![0xCC; length];
    patch[0] = 0xE9;
    patch[1..NEAR].copy_from_slice(&distance(target + NEAR, page)?);
    // SAFETY: the function's first whole instructions.
    unsafe { overwrite(target, &patch)? };
    Ok(trampoline)
}

/// Sends the one call at `site` to `detour`, and returns what it called.
///
/// # Safety
/// `site` is a direct call, or one through a rip-relative pointer, of the same
/// ABI as `detour`, and no thread is running it.
pub unsafe fn call(site: usize, detour: usize) -> Result<usize, String> {
    // SAFETY: the longer of the two calls.
    let bytes = unsafe { std::slice::from_raw_parts(site as *const u8, NEAR + 1) };
    let relative = |at: usize, from: usize| {
        let by = i32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
        from.wrapping_add_signed(by as isize)
    };
    let (original, length) = match bytes {
        [0xE8, ..] => (relative(1, site + NEAR), NEAR),
        [0xFF, 0x15, ..] => {
            let slot = relative(2, site + NEAR + 1);
            // SAFETY: the pointer the call reads.
            (unsafe { (slot as *const usize).read() }, NEAR + 1)
        }
        _ => return Err(format!("no call at {site:#x}")),
    };
    let page = page_near(site)?;
    let jump = far_jump(detour);
    // SAFETY: a fresh writable page.
    unsafe { (page as *mut u8).copy_from_nonoverlapping(jump.as_ptr(), jump.len()) };
    seal(page)?;
    // A longer call gets an address-size prefix, so it returns where it did.
    let mut patch = vec![0x67; length - NEAR];
    patch.push(0xE8);
    patch.extend(distance(site + length, page)?);
    // SAFETY: exactly the old instruction.
    unsafe { overwrite(site, &patch)? };
    Ok(original)
}

/// Writes each `(address, value)`, leaving every page protected as it was.
///
/// # Safety
/// Each address is a word of this program that may hold its value, and that no
/// thread is using.
pub unsafe fn words(writes: &[(usize, usize)]) -> Result<(), String> {
    for &(at, value) in writes {
        unsafe { overwrite(at, &value.to_le_bytes())? };
    }
    Ok(())
}

/// Changes the byte at `at`, which is `from`, to `to`.
///
/// # Safety
/// The program runs well with either, and no other thread is running it.
pub unsafe fn byte(at: usize, from: u8, to: u8) -> Result<(), String> {
    use std::os::unix::fs::FileExt;
    // SAFETY: the caller's word that this is mapped code.
    if unsafe { (at as *const u8).read_volatile() } != from {
        return Err(format!("the byte at {at:#x} is another one"));
    }
    // Written through the kernel, the page never has to stop being code.
    let memory = std::fs::File::options().write(true).open("/proc/self/mem");
    let written = memory.and_then(|memory| memory.write_all_at(&[to], at as u64));
    written.map_err(|error| format!("{at:#x} cannot be written: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{arch::naked_asm, hint::black_box};

    type Unary = extern "C" fn(u64) -> u64;

    static ADDEND: u64 = 1000;

    /// Starts with a rip-relative load.
    #[unsafe(naked)]
    extern "C" fn loads(_: u64) -> u64 {
        naked_asm!("mov rax, [rip + {0}]", "add rax, rdi", "ret", sym ADDEND)
    }

    /// Starts with a short branch out of the overwritten bytes.
    #[unsafe(naked)]
    extern "C" fn branches(_: u64) -> u64 {
        naked_asm!(
            "test rdi, rdi",
            "jz 2f",
            "mov rax, rdi",
            "ret",
            "2:",
            "mov eax, 7",
            "ret"
        )
    }

    #[unsafe(naked)]
    extern "C" fn calls_loads(_: u64) -> u64 {
        naked_asm!("push rax", "call {0}", "pop rcx", "ret", sym loads)
    }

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
        let site = calls_loads as *const () as usize + 1;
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
}
