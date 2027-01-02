//! Where the program's functions are, and what refers to what.
mod scan;
#[cfg(test)]
mod tests;

use super::image::{Image, Segment};
use iced_x86::{FlowControl, Instruction, OpKind};
use memchr::memmem::Finder;
pub(super) use scan::decode;
use scan::{functions, held, scan, words};
use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, PoisonError, RwLock},
};

/// `(target, site)`, both from the image's base, sorted.
type Refs = Vec<(u32, u32)>;

pub struct Index {
    pub image: Image,
    /// Each function's start and end from the base, sorted by start.
    functions: Vec<(u32, u32)>,
    /// Calls, and jumps that leave their function.
    calls: Refs,
    /// Memory operands relative to the instruction pointer.
    addresses: Refs,
    /// Every aligned word of data that points into the program, by what it points to.
    pointers: Refs,
    /// What was decoded or looked for already: patches often want the same.
    decoded: Known<usize, Vec<Instruction>>,
    texts: Known<Vec<u8>, Vec<usize>>,
}

/// Answers that do not change, by what was asked.
struct Known<K, V>(RwLock<HashMap<K, Arc<V>>>);

impl<K: std::hash::Hash + Eq, V> Known<K, V> {
    fn new() -> Self {
        Self(RwLock::default())
    }

    /// Two that ask for the same at once both find it out, rather than wait.
    fn get<Q>(&self, key: &Q, find: impl FnOnce() -> V) -> Arc<V>
    where
        K: std::borrow::Borrow<Q>,
        Q: std::hash::Hash + Eq + ToOwned<Owned = K> + ?Sized,
    {
        let known = self.0.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = known.get(key) {
            return known.clone();
        }
        drop(known);
        let found = Arc::new(find());
        let mut known = self.0.write().unwrap_or_else(PoisonError::into_inner);
        known.insert(key.to_owned(), found.clone());
        found
    }
}

/// A place a Rust panic or log call names: its source file, line and column.
#[derive(Debug, PartialEq, Eq)]
pub struct Location {
    pub file: &'static str,
    pub line: u32,
    pub column: u32,
}

impl Index {
    pub fn new(image: Image) -> Result<Self, String> {
        let functions = functions(&image).ok_or("the unwind table could not be read")?;
        let threads = std::thread::available_parallelism().map_or(1, |count| count.get());
        let chunk = functions.len().div_ceil(threads).max(1);
        let (mut calls, mut addresses) = (Vec::new(), Vec::new());
        let mut pointers = Vec::new();
        std::thread::scope(|scope| {
            let held = scope.spawn(|| held(&image));
            let workers = functions
                .chunks(chunk)
                .map(|functions| scope.spawn(|| scan(&image, functions)))
                .collect::<Vec<_>>();
            for worker in workers {
                let (found_calls, found_addresses) = worker.join().expect("decoding panicked");
                calls.extend(found_calls);
                addresses.extend(found_addresses);
            }
            pointers = held.join().expect("reading data panicked");
        });
        std::thread::scope(|scope| {
            scope.spawn(|| calls.sort_unstable());
            addresses.sort_unstable();
        });
        Ok(Self {
            image,
            functions,
            calls,
            addresses,
            pointers,
            decoded: Known::new(),
            texts: Known::new(),
        })
    }

    /// The function that holds `addr`.
    pub fn function(&self, addr: usize) -> Option<Range<usize>> {
        let offset = u32::try_from(addr.checked_sub(self.image.base)?).ok()?;
        let after = self
            .functions
            .partition_point(|&(start, _)| start <= offset);
        let &(start, end) = self.functions.get(after.checked_sub(1)?)?;
        (offset < end).then(|| self.image.base + start as usize..self.image.base + end as usize)
    }

    /// The instructions of the function that holds `addr`.
    pub fn code(&self, addr: usize) -> Vec<Instruction> {
        let Some(range) = self.function(addr) else {
            return Vec::new();
        };
        let start = range.start;
        let decode = || decode(&self.image, range).into_iter().flatten().collect();
        self.decoded.get(&start, decode).to_vec()
    }

    fn sites<'a>(&'a self, refs: &'a Refs, target: usize) -> impl Iterator<Item = usize> + 'a {
        let target = target
            .checked_sub(self.image.base)
            .and_then(|offset| u32::try_from(offset).ok());
        let from = target.map_or(refs.len(), |target| {
            refs.partition_point(|&(at, _)| at < target)
        });
        refs[from..]
            .iter()
            .take_while(move |&&(at, _)| Some(at) == target)
            .map(|&(_, site)| self.image.base + site as usize)
    }

    /// What `one` calls or jumps to, also through an import slot.
    pub fn callee(&self, one: &Instruction) -> Option<usize> {
        match one.flow_control() {
            FlowControl::Call | FlowControl::UnconditionalBranch => {
                (one.op0_kind() == OpKind::NearBranch64).then(|| one.near_branch_target() as usize)
            }
            FlowControl::IndirectCall | FlowControl::IndirectBranch => {
                if !one.is_ip_rel_memory_operand() {
                    return None;
                }
                let target = self.image.word(one.ip_rel_memory_address() as usize)?;
                self.image.is_code(target).then_some(target)
            }
            _ => None,
        }
    }

    /// The calls in the function at `function`, and the jumps that leave it, as
    /// `(site, callee)`.
    pub fn calls(&self, function: usize) -> Vec<(usize, usize)> {
        let own = self.function(function).unwrap_or(function..function);
        self.code(function)
            .iter()
            .filter_map(|one| Some((one.ip() as usize, self.callee(one)?)))
            .filter(|(_, callee)| !own.contains(callee) || *callee == own.start)
            .collect()
    }

    /// Where `target` is called or jumped to from another function.
    pub fn call_sites(&self, target: usize) -> impl Iterator<Item = usize> + '_ {
        self.sites(&self.calls, target)
    }

    /// The instructions that refer to the memory at `target`.
    pub fn references(&self, target: usize) -> impl Iterator<Item = usize> + '_ {
        self.sites(&self.addresses, target)
    }

    /// Where `target` is called: directly, or through a slot that holds it.
    pub fn callers(&self, target: usize) -> Vec<usize> {
        self.call_sites(target).collect()
    }

    /// The starts of the functions as long as `size` allows whose code `wanted`
    /// accepts, in order.
    pub fn search(
        &self,
        size: Range<u32>,
        wanted: impl Fn(&[Instruction]) -> bool + Sync,
    ) -> Vec<usize> {
        let threads = std::thread::available_parallelism().map_or(1, |count| count.get());
        let chunk = self.functions.len().div_ceil(threads).max(1);
        let look = |functions: &[(u32, u32)]| {
            let mut code = Vec::new();
            functions
                .iter()
                .filter(|(start, end)| size.contains(&(end - start)))
                .map(|&(start, end)| {
                    self.image.base + start as usize..self.image.base + end as usize
                })
                .filter(|range| {
                    code.clear();
                    code.extend(decode(&self.image, range.clone()).into_iter().flatten());
                    wanted(&code)
                })
                .map(|range| range.start)
                .collect::<Vec<_>>()
        };
        std::thread::scope(|scope| {
            let workers = self
                .functions
                .chunks(chunk)
                .map(|functions| scope.spawn(|| look(functions)))
                .collect::<Vec<_>>();
            workers
                .into_iter()
                .flat_map(|worker| worker.join().expect("searching panicked"))
                .collect()
        })
    }

    /// The instruction at `addr`.
    pub fn instruction(&self, addr: usize) -> Option<Instruction> {
        self.code(addr)
            .into_iter()
            .find(|instruction| instruction.ip() as usize == addr)
    }

    /// The words of writable data that hold `target`: table and import slots.
    pub fn slots(&self, target: usize) -> Vec<usize> {
        let mut slots = self.words(target);
        slots.retain(|&at| self.image.segment(at).is_some_and(Segment::writable));
        slots
    }

    /// Every place `text` is in the program's data.
    pub fn text(&self, text: &[u8]) -> Vec<usize> {
        if text.is_empty() {
            return Vec::new();
        }
        let find = || {
            let finder = Finder::new(text);
            let mut found = Vec::new();
            for segment in self.image.segments.iter().filter(|it| !it.executable()) {
                let mut from = 0;
                while let Some(at) = finder.find(&segment.bytes[from..]) {
                    found.push(segment.addr + from + at);
                    from += at + 1;
                }
            }
            found
        };
        self.texts.get(text, find).to_vec()
    }

    /// The starts of the functions that refer to `text`, directly or through a
    /// `&str` kept in data.
    pub fn users(&self, text: &[u8]) -> Vec<usize> {
        let mut targets = self.text(text);
        let held = targets
            .iter()
            .flat_map(|&at| self.words(at))
            .filter(|&slot| self.image.word(slot + 8) == Some(text.len()))
            .collect::<Vec<_>>();
        targets.extend(held);
        self.referrers(targets)
    }

    /// The starts of the functions that name a place in a source file whose path
    /// ends with `file`.
    pub fn naming(&self, file: &str) -> Vec<usize> {
        const LONGEST: usize = 512;
        let places = self.text(file.as_bytes()).into_iter().flat_map(|at| {
            let end = at + file.len();
            // A `&str` that ends there starts at most that long before.
            let starts = (end + 1).saturating_sub(LONGEST)..at + 1;
            let held = self
                .held(starts)
                .filter(move |&(start, slot)| self.image.word(slot + 8) == Some(end - start));
            held.map(|(_, slot)| slot)
        });
        self.referrers(places)
    }

    /// The starts of the functions that refer to any of `targets`.
    pub fn referrers(&self, targets: impl IntoIterator<Item = usize>) -> Vec<usize> {
        let mut found = targets
            .into_iter()
            .flat_map(|target| self.references(target))
            .filter_map(|site| self.function(site))
            .map(|function| function.start)
            .collect::<Vec<_>>();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The words of data that point into `targets`: where to, and where they are.
    fn held(&self, targets: Range<usize>) -> impl Iterator<Item = (usize, usize)> + '_ {
        let base = self.image.base;
        let from = self
            .pointers
            .partition_point(|&(to, _)| base + (to as usize) < targets.start);
        self.pointers[from..]
            .iter()
            .map(move |&(to, at)| (base + to as usize, base + at as usize))
            .take_while(move |(to, _)| targets.contains(to))
    }

    /// Every aligned word of the program's data that holds `value`, in order.
    pub fn words(&self, value: usize) -> Vec<usize> {
        if self.image.segment(value).is_some() {
            return self.held(value..value + 1).map(|(_, at)| at).collect();
        }
        let segments = self.image.segments.iter();
        let data = segments.filter(|segment| !segment.executable());
        let words = data.flat_map(words).filter(|&(_, word)| word == value);
        words.map(|(at, _)| at).collect()
    }

    /// The `core::panic::Location` at `addr`, if one is there.
    pub fn location(&self, addr: usize) -> Option<Location> {
        let length = self.image.word(addr + 8)?;
        if !(4..512).contains(&length) {
            return None;
        }
        let file = self.image.read(self.image.word(addr)?, length)?;
        let file = std::str::from_utf8(file).ok()?;
        let place = self.image.read(addr + 16, 8)?;
        let line = u32::from_le_bytes(place[..4].try_into().ok()?);
        let column = u32::from_le_bytes(place[4..].try_into().ok()?);
        (file.ends_with(".rs") && line > 0 && column > 0).then_some(Location { file, line, column })
    }
}
