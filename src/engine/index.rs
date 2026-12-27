//! Where the program's functions are, and what refers to what.
use super::{
    frame::flatten,
    image::{Bounds, Image, Segment},
};
use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, OpKind, Register};
use memchr::memmem::Finder;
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

impl Location {
    /// Whether it is in a source file whose path ends with `file`, however that is spelled.
    pub fn is_in(&self, file: &str) -> bool {
        spellings(file).any(|file| self.file.ends_with(&file))
    }
}

/// The ways a build spells the end of a path `file`: as it is, and as one for Windows has
/// it, which joins by backslashes what follows a crate's `src`, or all of it where that
/// is no part of it.
fn spellings(file: &str) -> impl Iterator<Item = String> {
    let (kept, joined) = file
        .rfind("src/")
        .map_or(("", file), |at| file.split_at(at + 3));
    let on_windows = format!("{kept}{}", joined.replace('/', "\\"));
    let other = (on_windows != file).then_some(on_windows);
    [Some(file.to_owned()), other].into_iter().flatten()
}

impl Index {
    pub fn new(image: Image) -> Result<Self, String> {
        let functions = functions(&image).ok_or("where the functions are could not be read")?;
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
        let decode = || {
            let mut code = decode(&self.image, range).into_iter().flatten().collect();
            flatten(&mut code);
            code
        };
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
                    flatten(&mut code);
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
        let ends = spellings(file).flat_map(|file| self.text(file.as_bytes()));
        let places = ends.flat_map(|at| {
            let end = at + file.len();
            // A `&str` that ends there starts at most that long before.
            let starts = (end + 1).saturating_sub(LONGEST)..at + 1;
            let held = self
                .held(starts)
                .filter(move |&(start, slot)| self.image.word(slot + 8) == Some(end - start));
            held.map(|(_, slot)| slot)
        });
        self.referrers(places.collect::<Vec<_>>())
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

/// The aligned words of `segment`, each with where it is.
fn words(segment: &Segment) -> impl Iterator<Item = (usize, usize)> + '_ {
    let skip = segment.addr.wrapping_neg() % 8;
    let (words, _) = segment.bytes[skip.min(segment.bytes.len())..].as_chunks::<8>();
    let words = words.iter().map(|word| usize::from_le_bytes(*word));
    words
        .enumerate()
        .map(move |(at, word)| (segment.addr + skip + at * 8, word))
}

/// Every word of data that points into the program, as [`Refs`].
fn held(image: &Image) -> Refs {
    let segments = image.segments.iter();
    let end = segments.map(|it| it.addr + it.bytes.len()).max();
    let range = image.base..end.unwrap_or(image.base);
    let data = image.segments.iter().filter(|it| !it.executable());
    let pointers = data
        .flat_map(words)
        .filter(|(_, word)| range.contains(word) && image.segment(*word).is_some());
    let offset = |at: usize| (at - image.base) as u32;
    let mut pointers = pointers
        .map(|(at, word)| (offset(word), offset(at)))
        .collect::<Refs>();
    pointers.sort_unstable();
    pointers
}

/// Where each function starts and ends, from the base, sorted.
fn functions(image: &Image) -> Option<Vec<(u32, u32)>> {
    match &image.bounds {
        Bounds::EhFrameHdr(header) => frames(image, *header),
        Bounds::Starts(starts) => Some(between(image, starts)),
        Bounds::Ranges(ranges) => Some(within(image, ranges)),
        Bounds::Unknown => None,
    }
}

/// Functions of which the starts and the ends are known.
fn within(image: &Image, ranges: &[(usize, usize)]) -> Vec<(u32, u32)> {
    let offset = |at: usize| u32::try_from(at.checked_sub(image.base)?).ok();
    let bounds = ranges
        .iter()
        .filter_map(|&(start, end)| Some((offset(start)?, offset(end)?)));
    bounds.collect()
}

/// Functions of which only the starts are known: each goes on up to the next one
/// or the end of its code, any padding included.
fn between(image: &Image, starts: &[usize]) -> Vec<(u32, u32)> {
    let offset = |at: usize| u32::try_from(at.checked_sub(image.base)?).ok();
    let next = starts.iter().skip(1).copied().chain([usize::MAX]);
    let bounds = starts.iter().zip(next).filter_map(|(&start, next)| {
        let code = image
            .segment(start)
            .filter(|segment| segment.executable())?;
        let end = next.min(code.addr + code.bytes.len());
        Some((offset(start)?, offset(end)?))
    });
    bounds.collect()
}

/// The functions in the sorted table of `.eh_frame_hdr`, with the length each
/// one's frame description gives.
fn frames(image: &Image, header: usize) -> Option<Vec<(u32, u32)>> {
    /// Signed words relative to their own place, and to the table's start.
    const PCREL_SDATA4: u8 = 0x1b;
    const DATAREL_SDATA4: u8 = 0x3b;
    const UDATA4: u8 = 0x03;
    if image.read(header, 4)? != [1, PCREL_SDATA4, UDATA4, DATAREL_SDATA4] {
        return None;
    }
    let int = |at: usize| {
        let bytes = image.read(at, 4)?;
        Some(i32::from_le_bytes(bytes.try_into().ok()?))
    };
    let count = usize::try_from(int(header + 8)?).ok()?;
    let table = image.read(header + 12, count.checked_mul(8)?)?;
    let relative = |at: usize, by: i32| at.wrapping_add_signed(by as isize);
    table
        .as_chunks::<8>()
        .0
        .iter()
        .map(|entry| {
            let (start, frame) = entry.split_at(4);
            let start = relative(header, i32::from_le_bytes(start.try_into().ok()?));
            let frame = relative(header, i32::from_le_bytes(frame.try_into().ok()?));
            // Length, CIE pointer, then start and size.
            if relative(frame + 8, int(frame + 8)?) != start {
                return None;
            }
            let size = usize::try_from(int(frame + 12)?).ok()?;
            let start = u32::try_from(start.checked_sub(image.base)?).ok()?;
            Some((start, start.checked_add(u32::try_from(size).ok()?)?))
        })
        .collect()
}

/// The instructions in `range`, which is code of `image`.
pub(super) fn decode(image: &Image, range: Range<usize>) -> Option<Decoder<'static>> {
    let bytes = image.read(range.start, range.len())?;
    Some(Decoder::with_ip(
        64,
        bytes,
        range.start as u64,
        DecoderOptions::NONE,
    ))
}

fn scan(image: &Image, functions: &[(u32, u32)]) -> (Refs, Refs) {
    let (mut calls, mut addresses) = (Vec::new(), Vec::new());
    let mut instruction = Instruction::default();
    let offset = |addr: u64| u32::try_from((addr as usize).checked_sub(image.base)?).ok();
    for &(start, end) in functions {
        let range = image.base + start as usize..image.base + end as usize;
        let Some(mut decoder) = decode(image, range) else {
            continue;
        };
        while decoder.can_decode() {
            decoder.decode_out(&mut instruction);
            let site = (instruction.ip() as usize - image.base) as u32;
            if instruction.op_count() > 0
                && instruction.op0_kind() == OpKind::NearBranch64
                && matches!(
                    instruction.flow_control(),
                    FlowControl::Call
                        | FlowControl::UnconditionalBranch
                        | FlowControl::ConditionalBranch
                )
                && let Some(target) = offset(instruction.near_branch_target())
                && (instruction.flow_control() == FlowControl::Call
                    || !(start..end).contains(&target))
            {
                calls.push((target, site));
            } else if matches!(
                instruction.flow_control(),
                FlowControl::IndirectCall | FlowControl::IndirectBranch
            ) && instruction.is_ip_rel_memory_operand()
            {
                let slot = instruction.ip_rel_memory_address() as usize;
                if image.segment(slot).is_some_and(Segment::writable)
                    && let Some(target) = image.word(slot)
                    && image.is_code(target)
                    && let Some(target) = offset(target as u64)
                {
                    calls.push((target, site));
                }
            }
            if instruction.memory_base() == Register::RIP
                && let Some(target) = offset(instruction.ip_rel_memory_address())
            {
                addresses.push((target, site));
            }
        }
    }
    (calls, addresses)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_found_by_either_spelling_of_its_file() {
        let place = |file| Location {
            file,
            line: 1,
            column: 1,
        };
        let windows = place(r"external/desktop/crates/client/src\ops\read_states.rs");
        assert!(windows.is_in("ops/read_states.rs"));
        assert!(windows.is_in("client/src/ops/read_states.rs"));
        assert!(!windows.is_in("ops/read_state.rs"));
        let linux = place("external/desktop/crates/client/src/ops/read_states.rs");
        assert!(linux.is_in("ops/read_states.rs") && linux.is_in("/src/ops/read_states.rs"));
        // The file a crate starts with is spelled the same everywhere.
        assert!(place("crates/http/src/lib.rs").is_in("http/src/lib.rs"));
    }

    #[cfg(all(
        any(target_os = "linux", target_os = "macos", target_os = "windows"),
        target_arch = "x86_64"
    ))]
    #[test]
    fn indexes_this_very_program() {
        #[inline(never)]
        fn callee() -> &'static [u8] {
            std::hint::black_box(b"a marker only this test holds")
        }
        let path = std::env::current_exe().unwrap();
        let index = Index::new(Image::open(&path).unwrap()).unwrap();
        assert!(!callee().is_empty());
        let users = index.users(b"a marker only this test holds");
        assert!(!users.is_empty());
        assert!(users.iter().any(|&user| index.call_sites(user).count() > 0));
        assert!(users.iter().all(|&user| !index.code(user).is_empty()));
        let location = index
            .image
            .segments
            .iter()
            .filter(|segment| !segment.executable())
            .flat_map(|segment| (segment.addr..segment.addr + segment.bytes.len()).step_by(8))
            .filter_map(|at| index.location(at))
            .find(|location| location.file.ends_with(".rs"));
        assert!(location.is_some());
    }

    /// Against Discord's own binary: `WAVEYCORD_BINARY=... cargo test -- --ignored`.
    #[test]
    #[ignore = "needs WAVEYCORD_BINARY"]
    fn indexes_discord() {
        let path = std::env::var_os("WAVEYCORD_BINARY").expect("WAVEYCORD_BINARY");
        let started = std::time::Instant::now();
        let image = Image::open(path.as_ref()).unwrap();
        let opened = started.elapsed();
        let index = Index::new(image).unwrap();
        println!(
            "opened {opened:?}, indexed {:?}",
            started.elapsed() - opened
        );
        assert!(index.functions.len() > 100_000);
    }
}
