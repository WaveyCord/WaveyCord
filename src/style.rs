//! `StyleRefinement` fields, read by name from Discord's own `Debug` impl.
//! `phoenix_sigs::locate::debug_layout` does not decode this struct on every
//! build, so the field calls are followed here.
use phoenix_sigs::{
    index::{Index, Op, Step, flow},
    layout,
};
use std::collections::HashMap;

pub struct Style {
    /// Offsets of the two pointers from a `Div` to its style.
    path: [usize; 2],
    gap: usize,
    padding: usize,
    size: usize,
    min_size: usize,
    basis: usize,
    grow: usize,
    shrink: usize,
    align_items: usize,
    justify_content: usize,
    font_style: usize,
    text_color: usize,
    position: usize,
    inset: usize,
}

pub const ALIGN_FLEX_START: u8 = 2;
pub const ALIGN_CENTER: u8 = 4;
pub const JUSTIFY_CENTER: u8 = 4;
/// All of the parent, as a `Length`.
const FULL: u64 = 0x3F80_0000_0000_0002;

pub fn locate(index: &Index<'_>, div_flex: usize, div_flex_col: usize) -> Result<Style, String> {
    let fields_of = |name: &[u8], known: &str| {
        index
            .text(name)
            .into_iter()
            .flat_map(|hit| index.loaders(hit..hit + 1))
            .map(|function| debug_fields(index, function.start))
            .find(|fields| fields.contains_key(known))
            .ok_or_else(|| format!("{} Debug impl not found", String::from_utf8_lossy(name)))
    };
    let sized = |fields: &HashMap<String, (usize, usize)>, name: &str, size: usize| match fields
        .get(name)
    {
        Some(&(offset, found)) if found == size => Ok(offset),
        found => Err(format!("style field {name} changed: {found:?}")),
    };
    let fields = fields_of(b"StyleRefinement", "flex_direction")?;
    let field = |name: &str, size: usize| sized(&fields, name, size);
    let texts = fields_of(b"TextStyleRefinement", "font_style")?;
    let (text, _) = *fields.get("text").ok_or("style has no text")?;
    let text = |name: &str, size: usize| sized(&texts, name, size).map(|offset| text + offset);
    let path = style_path(index, div_flex, field("display", 1)?)?;
    if style_path(index, div_flex_col, field("flex_direction", 1)?)? != path {
        return Err("native builders disagree on the style path".into());
    }
    Ok(Style {
        path,
        gap: field("gap", 16)?,
        padding: field("padding", 32)?,
        size: field("size", 16)?,
        min_size: field("min_size", 16)?,
        basis: field("flex_basis", 8)?,
        grow: field("flex_grow", 8)?,
        shrink: field("flex_shrink", 8)?,
        align_items: field("align_items", 1)?,
        justify_content: field("justify_content", 1)?,
        font_style: text("font_style", 1)?,
        text_color: text("color", 20)?,
        position: field("position", 1)?,
        inset: field("inset", 32)?,
    })
}

/// The pointers a native builder loads, from its `Div` argument, to store one
/// byte at `field`. Discord inlines the style getter, so there is no function to
/// call: the builder's only direct call may be its panic path.
fn style_path(index: &Index<'_>, builder: usize, field: usize) -> Result<[usize; 2], String> {
    let function = index.func(builder)?;
    let steps = function.steps();
    let div = index.isa.slot_arg(0).ok_or("native Div argument missing")?;
    let mut paths = Vec::new();
    flow::follow(index.isa, &steps, div, |step, holds| {
        let Op::Load {
            reg: inner,
            base,
            offset: first @ 0..,
            size: 8,
        } = step.op
        else {
            return;
        };
        let mut next = steps.iter().skip_while(|next| next.at <= step.at);
        if holds(base)
            && let Some(Op::Load {
                reg: style,
                base,
                offset: second @ 0..,
                size: 8,
            }) = next.next().map(|step| step.op)
            && base == inner
            && let Some(Op::Store {
                base,
                offset,
                size: 1,
                ..
            }) = next.next().map(|step| step.op)
            && base == style
            && offset == field as isize
            && first as usize + 8 <= layout::DIV_CAP
        {
            paths.push([first as usize, second as usize]);
        }
    });
    paths.dedup();
    match paths.as_slice() {
        [path] => Ok(*path),
        _ => Err("native builder's style path not found".into()),
    }
}

/// Each `debug_struct` field call in `address`: name, offset from `self` and
/// the size its vtable records.
fn debug_fields(index: &Index<'_>, address: usize) -> HashMap<String, (usize, usize)> {
    const BASE: isize = 1 << 40;
    let mut out = HashMap::new();
    let Ok(function) = index.func(address) else {
        return out;
    };
    let mut steps = function.steps().to_vec();
    let (Some(&first), Some(this)) = (steps.first(), index.isa.arg(0)) else {
        return out;
    };
    steps.insert(
        0,
        Step {
            at: first.at.wrapping_sub(1),
            len: 0,
            op: Op::Offset {
                reg: this,
                base: index.isa.sp(),
                offset: BASE,
            },
            writeback: None,
            writes: 0,
            ..first
        },
    );
    flow::walk(index.isa, &steps, |_, step, registers| {
        let arg = |i| index.isa.arg(i).map(|reg| registers[reg as usize]);
        if let Op::Call(_) = step.op
            && let Some(flow::Val::Addr(name)) = arg(1)
            && let Some(flow::Val::Imm(length @ 1..64)) = arg(2)
            && let Some(flow::Val::Stack(value)) = arg(3)
            && let Some(flow::Val::Addr(vtable)) = arg(4)
            && value >= BASE
            && let Some(name) = index.image.read(name, length as usize)
            && let Some(size) = index.image.read_usize(vtable + 8)
        {
            out.insert(
                String::from_utf8_lossy(name).into_owned(),
                ((value - BASE) as usize, size),
            );
        }
    });
    out
}

/// Writes one live `Div`'s style. Lengths are rems, so they follow zoom.
pub struct Pen<'a> {
    at: &'a Style,
    ptr: *mut u8,
}

impl Style {
    /// Where a style keeps its text's color, and whether it leans.
    pub fn text_offsets(&self) -> (usize, usize) {
        (self.text_color, self.font_style)
    }

    pub fn path(&self) -> [usize; 2] {
        self.path
    }

    /// The boxed `Interactivity` that holds `div`'s style.
    ///
    /// # Safety
    /// As for [`Style::pen`].
    pub unsafe fn interactivity(&self, div: *mut u8) -> Option<*mut u8> {
        let inner = unsafe { div.add(self.path[0]).cast::<*mut u8>().read_unaligned() };
        (!inner.is_null()).then_some(inner)
    }

    /// # Safety
    /// `div` is a live native `Div` that came from the `flex` builder, which
    /// has already checked that its element storage is valid.
    pub unsafe fn pen(&self, div: *mut u8) -> Option<Pen<'_>> {
        let inner = unsafe { self.interactivity(div)? };
        let ptr = unsafe { inner.add(self.path[1]).cast::<*mut u8>().read_unaligned() };
        (!ptr.is_null()).then_some(Pen { at: self, ptr })
    }
}

impl Pen<'_> {
    // Every offset was size-checked against the field it names.
    fn put<T>(&self, at: usize, value: T) {
        unsafe { self.ptr.add(at).cast::<T>().write_unaligned(value) };
    }

    fn lengths(&self, at: usize, count: usize, rems: f32) {
        for field in 0..count {
            self.put(at + field * 8, (u64::from(rems.to_bits()) << 32) | 1);
        }
    }

    pub fn gap(&self, rems: f32) {
        self.lengths(self.at.gap, 2, rems);
    }

    /// Sides are kept in the order top, right, bottom, left.
    pub fn padding_left(&self, rems: f32) {
        self.lengths(self.at.padding + 3 * 8, 1, rems);
    }

    pub fn padding_top(&self, rems: f32) {
        self.lengths(self.at.padding, 1, rems);
    }

    /// Has the text inside lean.
    pub fn italic(&self) {
        const ITALIC: u8 = 1;
        self.put(self.at.font_style, ITALIC);
    }

    /// As wide as the parent.
    pub fn full_width(&self) {
        self.put(self.at.size, FULL);
    }

    /// Covers the parent.
    pub fn cover(&self) {
        const ABSOLUTE: u8 = 1;
        self.put(self.at.position, ABSOLUTE);
        self.lengths(self.at.inset, 4, 0.0);
        self.put(self.at.size, [FULL; 2]);
    }

    /// An equal share of the row, however long the content.
    pub fn share(&self) {
        self.put(self.at.grow, [1u32, 1f32.to_bits()]);
        self.lengths(self.at.basis, 1, 0.0);
        self.lengths(self.at.min_size, 1, 0.0);
    }

    pub fn no_shrink(&self) {
        self.put(self.at.shrink, [1u32, 0]);
    }

    pub fn align_items(&self, value: u8) {
        self.put(self.at.align_items, value);
    }

    pub fn justify_content(&self, value: u8) {
        self.put(self.at.justify_content, value);
    }
}
