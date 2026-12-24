// Native ABI/locator bindings adapted from Sunbird (EUPL-1.2); see THIRD_PARTY.md.
use crate::plugins::PLUGINS;
use phoenix_sigs::{
    index::{Index, Op, Reg, flow},
    layout,
    locate::{
        abi::{Abi, Arg::Ptr},
        debug_layout,
    },
};
use std::{collections::HashMap, ffi::c_void, sync::OnceLock};

pub struct Symbols {
    caller_loc: usize,
    div_new: usize,
    div_flex: usize,
    div_flex_col: usize,
    div_child_div: usize,
    div_into_any: usize,
    text_block: usize,
    div_push_any: usize,
    children_offset: usize,
    style: Option<Style>,
}

struct Style {
    get: usize,
    gap: usize,
    padding: usize,
    radii: usize,
}

pub fn locate(index: &Index<'_>) -> Result<Symbols, String> {
    let logs = index
        .literal(b"phoenix-upload-logs")
        .one("native upload logs row")?;
    let hits = index.text(b"phoenix-upload-logs");
    let [hit] = hits.as_slice() else {
        return Err("upload logs label is ambiguous".into());
    };
    let anchor = index
        .loads_of(*hit..*hit + 1)
        .into_iter()
        .find(|(site, _)| (logs.start..logs.end).contains(site))
        .map(|(site, _)| site)
        .ok_or("upload logs label load missing")?;
    let calls = logs.calls_at();
    let steps = logs.steps();
    let mut runs = HashMap::<[usize; 3], (usize, usize)>::new();
    for (at, window) in calls.windows(3).enumerate() {
        let before = at
            .checked_sub(1)
            .map_or(logs.start, |previous| calls[previous].0);
        if let Some(location) = steps
            .iter()
            .filter(|step| (before..window[0].0).contains(&step.at))
            .find_map(|step| match step.op {
                Op::Addr { target, .. } if index.location_at(target).is_some() => Some(target),
                _ => None,
            })
        {
            runs.entry([window[0].1, window[1].1, window[2].1])
                .or_insert((0, location))
                .0 += 1;
        }
    }
    let runs = runs
        .into_iter()
        .filter(|(_, (count, _))| *count >= 2)
        .collect::<Vec<_>>();
    let [([div_new, div_flex, div_flex_col], (_, caller_loc))] = runs.as_slice() else {
        return Err("native column constructors are ambiguous".into());
    };
    let rows = calls
        .iter()
        .filter(|(site, _)| *site > anchor)
        .filter_map(|(_, target)| {
            let function = index.func(*target).ok()?;
            let calls = function.calls();
            (calls.first() == Some(div_new) && calls.iter().take(4).any(|call| call == div_flex))
                .then_some(*target)
        })
        .collect::<Vec<_>>();
    let [action_row] = rows.as_slice() else {
        return Err("native text row constructor is ambiguous".into());
    };
    let row = index.func(*action_row)?.calls();
    let second = row
        .iter()
        .skip(1)
        .position(|call| call == div_new)
        .ok_or("text row has no second column")?
        + 1;
    if second < 4 {
        return Err("native text column changed".into());
    }
    let div_child_div = row[second - 1];
    let text_block = row[second - 4];
    if !row[second..].contains(&div_child_div) {
        return Err("native child builder changed".into());
    }
    let mut ranked = HashMap::<usize, usize>::new();
    for site in index.func(*action_row)?.flat_call_sites() {
        if let Some(next) = index
            .function(site)
            .and_then(|function| function.calls_at().into_iter().find(|(at, _)| *at > site))
        {
            *ranked.entry(next.1).or_default() += 1;
        }
    }
    let mut ranked = ranked
        .into_iter()
        .map(|(address, count)| (count, address))
        .collect::<Vec<_>>();
    ranked.sort_unstable_by(|a, b| b.cmp(a));
    let div_into_any = match ranked.as_slice() {
        [(first, address), (next, _), ..] if first > next => *address,
        [(_, address)] => *address,
        _ => return Err("native element conversion is ambiguous".into()),
    };
    for (name, address) in [
        ("Div::new", *div_new),
        ("Div::flex", *div_flex),
        ("Div::flex_col", *div_flex_col),
        ("Div::into_any", div_into_any),
    ] {
        Abi::sret(&[Ptr]).check(index, name, address)?;
    }
    Abi::sret(&[Ptr, Ptr]).check(index, "Div::child", div_child_div)?;
    Abi::sret(&[Ptr, Ptr]).check(index, "native TextBlock", text_block)?;
    for address in [*div_new, div_child_div, text_block] {
        let slot = index.isa.slot().ok_or("native return slot missing")?;
        let extent = constructor_extent(index, address, &[(slot, 0)], 2)?;
        if extent == 0 || extent > layout::DIV_CAP {
            return Err(format!(
                "native text constructor writes {extent} bytes; buffer is {}",
                layout::DIV_CAP
            ));
        }
    }
    let child = index.func(div_child_div)?;
    let mut children = Vec::new();
    let parent = index
        .isa
        .slot_arg(0)
        .ok_or("native parent argument missing")?;
    let first = index.isa.arg(0).ok_or("native child argument missing")?;
    let steps = child.steps();
    flow::follow(index.isa, &steps, parent, |step, holds| {
        if let Op::Offset { reg, base, offset } = step.op
            && reg == first
            && holds(base)
            && offset > 0
            && (offset as usize + 24) <= layout::DIV_CAP
            && let Some(callee) = steps
                .iter()
                .skip_while(|next| next.at <= step.at)
                .take_while(|next| !matches!(next.op, Op::Branch(_) | Op::Jump(_)))
                .find_map(|next| match next.op {
                    Op::Call(callee) => Some(callee),
                    _ => None,
                })
        {
            children.push((callee, offset as usize));
        }
    });
    children.sort_unstable();
    children.dedup();
    let [(div_push_any, children_offset)] = children.as_slice() else {
        return Err("native child element push is ambiguous".into());
    };
    Abi::plain(&[Ptr, Ptr]).check(index, "native child element push", *div_push_any)?;
    let style = (|| {
        let get = *index.func(*div_flex).ok()?.calls().first()?;
        Abi::plain(&[Ptr])
            .check(index, "native Div style", get)
            .ok()?;
        let fields = debug_layout::fields(
            index,
            b"StyleRefinement",
            &[b"gap", b"padding", b"corner_radii"],
        )
        .ok()?;
        if fields
            .iter()
            .zip([16, 32, 32])
            .any(|(field, size)| field.size(index) != Some(size))
        {
            return None;
        }
        Some(Style {
            get,
            gap: fields[0].offset,
            padding: fields[1].offset,
            radii: fields[2].offset,
        })
    })();
    if style.is_none() {
        eprintln!("[waveycord] Card spacing layout unavailable; using native rows.");
    }
    Ok(Symbols {
        caller_loc: *caller_loc,
        div_new: *div_new,
        div_flex: *div_flex,
        div_flex_col: *div_flex_col,
        div_child_div,
        div_into_any,
        text_block,
        div_push_any: *div_push_any,
        children_offset: *children_offset,
        style,
    })
}

fn constructor_extent(
    index: &Index<'_>,
    address: usize,
    seeds: &[(Reg, isize)],
    depth: usize,
) -> Result<usize, String> {
    const BASE: isize = 1 << 40;
    let mut steps = index.func(address)?.flat_steps();
    let first = *steps.first().ok_or("empty native constructor")?;
    steps.splice(
        0..0,
        seeds
            .iter()
            .map(|&(reg, offset)| phoenix_sigs::index::Step {
                at: first.at.wrapping_sub(1),
                len: 0,
                op: Op::Offset {
                    reg,
                    base: index.isa.sp(),
                    offset: BASE + offset,
                },
                writeback: None,
                writes: 0,
                ..first
            }),
    );
    let mut extent = 0;
    let mut nested = Vec::new();
    flow::walk(index.isa, &steps, |_, step, registers| {
        let offset = |reg: Reg| match registers[reg as usize] {
            flow::Val::Stack(at) if at >= BASE / 2 => Some(at - BASE),
            _ => None,
        };
        let store = match step.op {
            Op::Store {
                base,
                offset: at,
                size,
                ..
            }
            | Op::VecStore {
                base,
                offset: at,
                size,
                ..
            } => Some((base, at, size as usize)),
            Op::StorePair {
                base,
                offset: at,
                size,
                ..
            }
            | Op::VecStorePair {
                base,
                offset: at,
                size,
                ..
            } => Some((base, at, size as usize * 2)),
            _ => None,
        };
        if let Some((base, at, size)) = store
            && let Some(at) = offset(base).and_then(|base| usize::try_from(base + at).ok())
        {
            extent = extent.max(at.saturating_add(size));
        }
        if flow::calls(step) {
            if let (Some(dest), Some(len)) = (index.isa.arg(0), index.isa.arg(2))
                && let Some(at) = offset(dest).and_then(|at| usize::try_from(at).ok())
                && let flow::Val::Imm(bytes) = registers[len as usize]
            {
                extent = extent.max(at.saturating_add(bytes as usize));
            } else if depth > 0
                && let Op::Call(callee) = step.op
            {
                let seeds = (0..32)
                    .filter(|&reg| reg != index.isa.sp())
                    .filter_map(|reg| offset(reg).map(|at| (reg, at)))
                    .collect::<Vec<_>>();
                if !seeds.is_empty() {
                    nested.push((callee, seeds));
                }
            }
        }
    });
    for (callee, seeds) in nested {
        extent = extent.max(constructor_extent(index, callee, &seeds, depth - 1)?);
    }
    Ok(extent)
}

#[repr(C)]
pub struct SharedString {
    tag: u8,
    padding: [u8; 7],
    text: *const u8,
    len: usize,
}

impl SharedString {
    pub const fn new(text: &'static str) -> Self {
        Self {
            tag: 0x18,
            padding: [0; 7],
            text: text.as_ptr(),
            len: text.len(),
        }
    }
}

#[repr(C, align(16))]
struct Div([u8; layout::DIV_CAP]);

type NewFn = unsafe extern "C" fn(*mut Div, *const c_void) -> *mut Div;
type ChainFn = unsafe extern "C" fn(*mut Div, *mut Div) -> *mut Div;
type ChildFn = unsafe extern "C" fn(*mut Div, *mut Div, *mut Div) -> *mut Div;
type TextFn = unsafe extern "C" fn(*mut Div, *const SharedString, *const SharedString) -> *mut Div;
type AnyFn = unsafe extern "C" fn(*mut c_void, *mut Div) -> *mut c_void;
static SYMBOLS: OnceLock<Symbols> = OnceLock::new();

pub fn initialize(symbols: Symbols) -> Result<(), String> {
    #[cfg(target_arch = "aarch64")]
    let symbols = {
        let mut symbols = symbols;
        for address in [
            &mut symbols.div_new,
            &mut symbols.div_flex,
            &mut symbols.div_flex_col,
            &mut symbols.div_child_div,
            &mut symbols.div_into_any,
            &mut symbols.text_block,
        ] {
            *address = phoenix_hook::image::sret_caller(*address)
                .ok_or("cannot allocate native ARM64 return-slot thunk")?;
        }
        symbols
    };
    SYMBOLS
        .set(symbols)
        .map_err(|_| "UI already initialized".into())
}

fn chain(address: usize, mut div: Div) -> Div {
    let mut out = Div([0; layout::DIV_CAP]);
    unsafe { std::mem::transmute::<usize, ChainFn>(address)(&mut out, &mut div) };
    out
}

fn text(symbols: &Symbols, title: &'static str, description: &'static str) -> Div {
    let mut out = Div([0; layout::DIV_CAP]);
    unsafe {
        std::mem::transmute::<usize, TextFn>(symbols.text_block)(
            &mut out,
            &SharedString::new(title),
            &SharedString::new(description),
        );
    }
    out
}

fn push(symbols: &Symbols, mut parent: Div, mut child: Div) -> Div {
    let mut out = Div([0; layout::DIV_CAP]);
    unsafe {
        std::mem::transmute::<usize, ChildFn>(symbols.div_child_div)(
            &mut out,
            &mut parent,
            &mut child,
        )
    };
    out
}

fn column(symbols: &Symbols, card: bool) -> Div {
    let mut div = Div([0; layout::DIV_CAP]);
    unsafe {
        std::mem::transmute::<usize, NewFn>(symbols.div_new)(
            &mut div,
            symbols.caller_loc as *const c_void,
        )
    };
    div = chain(symbols.div_flex, div);
    div = chain(symbols.div_flex_col, div);
    if let Some(style) = &symbols.style {
        let pointer = unsafe {
            std::mem::transmute::<usize, unsafe extern "C" fn(*mut Div) -> *mut u8>(style.get)(
                &mut div,
            )
        };
        if !pointer.is_null() {
            for (offset, count, rems) in [
                (style.gap, 2, if card { 0.5f32 } else { 1.0f32 }),
                (style.padding, 4, if card { 1.0 } else { 0.0 }),
                (style.radii, 4, 0.5),
            ] {
                for field in 0..count {
                    unsafe {
                        pointer
                            .add(offset + field * 8)
                            .cast::<u64>()
                            .write_unaligned((u64::from(rems.to_bits()) << 32) | 1)
                    };
                }
            }
        }
    }
    div
}

// SAFETY: called only with Discord's live AnyElement return slot, on its render thread.
pub unsafe fn render(out: *mut c_void, native: *mut AnyElement) {
    let symbols = SYMBOLS.get().unwrap();
    let mut root = column(symbols, false);
    root = push(
        symbols,
        root,
        text(symbols, "Waveycord", "Native Phoenix mod settings"),
    );
    root = push(
        symbols,
        root,
        text(
            symbols,
            "Plugins",
            "Local staff settings are visible. Other plugins are placeholders and do not run.",
        ),
    );
    static LABELS: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    let labels = LABELS.get_or_init(|| {
        PLUGINS
            .iter()
            .map(|plugin| {
                let status = if plugin.required {
                    "Enabled · Required"
                } else {
                    "Unavailable"
                };
                let title: &'static str =
                    Box::leak(format!("{} · {status}", plugin.name).into_boxed_str());
                let author: &'static str = Box::leak(
                    format!(
                        "By {}{}",
                        plugin
                            .authors
                            .iter()
                            .map(|author| format!("{} ({}n)", author.name, author.id))
                            .collect::<Vec<_>>()
                            .join(", "),
                        if plugin.start.is_none() {
                            " · Coming later"
                        } else {
                            ""
                        }
                    )
                    .into_boxed_str(),
                );
                (title, author)
            })
            .collect()
    });
    for (plugin, &(title, author)) in PLUGINS.iter().zip(labels) {
        let mut card = push(
            symbols,
            column(symbols, true),
            text(symbols, title, plugin.description),
        );
        card = push(symbols, card, text(symbols, author, ""));
        root = push(symbols, root, card);
    }
    root = push(
        symbols,
        root,
        text(
            symbols,
            "Phoenix developer settings",
            "Original native controls; server-side permissions remain unchanged.",
        ),
    );
    unsafe {
        std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut AnyElement)>(
            symbols.div_push_any,
        )(
            root.0.as_mut_ptr().add(symbols.children_offset).cast(),
            native,
        );
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(out, &mut root);
    }
}

#[repr(C, align(8))]
pub struct AnyElement(pub [u8; layout::ANY_ELEMENT]);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_string_layout_matches_the_static_variant() {
        let value = SharedString::new("Waveycord");
        assert_eq!(std::mem::size_of::<SharedString>(), 24);
        assert_eq!(value.tag, 0x18);
        assert_eq!(value.len, 9);
        assert_eq!(value.text, "Waveycord".as_ptr());
    }
}
