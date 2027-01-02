//! Composable binary query helpers shared across engine and plugin locators.
use super::{index::Index, one};
use iced_x86::{Instruction, Mnemonic};

/// Fluent query facade over an indexed Discord binary.
#[derive(Clone, Copy)]
pub struct Query<'a> {
    index: &'a Index,
}

impl<'a> Query<'a> {
    #[inline]
    pub const fn new(index: &'a Index) -> Self {
        Self { index }
    }

    /// Returns the unique function referencing `needle`, or a structured error naming `what`.
    pub fn unique_user(&self, needle: &[u8], what: &str) -> Result<usize, String> {
        one(self.index.users(needle), what)
    }

    /// Returns sorted, deduplicated starting addresses of functions calling `target`.
    pub fn unique_callers(&self, target: usize) -> Vec<usize> {
        let mut callers: Vec<usize> = self
            .index
            .callers(target)
            .into_iter()
            .filter_map(|site| self.index.function(site))
            .map(|range| range.start)
            .collect();
        callers.sort_unstable();
        callers.dedup();
        callers
    }

    /// Returns sorted, deduplicated callees invoked by `function`.
    pub fn distinct_callees(&self, function: usize) -> Vec<usize> {
        let mut callees: Vec<usize> = self
            .index
            .calls(function)
            .into_iter()
            .map(|(_, callee)| callee)
            .collect();
        callees.sort_unstable();
        callees.dedup();
        callees
    }

    /// Returns callees invoked by `function` in execution order after `after_ip`.
    pub fn callees_after(&self, function: usize, after_ip: usize) -> Vec<usize> {
        self.index
            .calls(function)
            .into_iter()
            .filter(|(site, _)| *site > after_ip)
            .map(|(_, callee)| callee)
            .collect()
    }

    /// Returns the IP of the first instruction inside `function` referencing `needle`.
    pub fn string_ref_ip(&self, function: usize, needle: &[u8]) -> Option<usize> {
        let places = self.index.text(needle);
        self.index
            .code(function)
            .iter()
            .find(|ins| {
                ins.is_ip_rel_memory_operand()
                    && places.contains(&(ins.ip_rel_memory_address() as usize))
            })
            .map(|ins| ins.ip() as usize)
    }

    /// Returns whether `caller` is the sole function calling `target`.
    pub fn only_calling(&self, target: usize, caller: usize) -> bool {
        let Some(own) = self.index.function(caller) else {
            return false;
        };
        let mut sites = self.index.call_sites(target).peekable();
        sites.peek().is_some() && sites.all(|site| own.contains(&site))
    }

    /// Returns whether `function` references a panic/caller location whose path ends with `suffix`.
    pub fn names_source(&self, function: usize, suffix: &str) -> bool {
        self.index.code(function).iter().any(|ins| {
            ins.is_ip_rel_memory_operand()
                && self
                    .index
                    .location(ins.ip_rel_memory_address() as usize)
                    .is_some_and(|location| location.file.ends_with(suffix))
        })
    }

    /// Returns whether `ins` has `mnemonic` and loads the exact `f64` constant `value` via RIP-relative memory.
    pub fn loads_f64(&self, ins: &Instruction, mnemonic: Mnemonic, value: f64) -> bool {
        if ins.mnemonic() != mnemonic || !ins.is_ip_rel_memory_operand() {
            return false;
        }
        let addr = ins.ip_rel_memory_address() as usize;
        self.index
            .image
            .read(addr, 8)
            .and_then(|bytes| bytes.try_into().ok())
            .is_some_and(|bytes| u64::from_le_bytes(bytes) == value.to_bits())
    }

    /// Reads a Rust `{ ptr: usize, len: usize }` byte slice stored in rodata at `slot`.
    pub fn read_slice(&self, slot: usize) -> Option<&'a [u8]> {
        let ptr = self.index.image.word(slot)?;
        let len = self.index.image.word(slot.checked_add(8)?)?;
        self.index.image.read(ptr, len)
    }
}
