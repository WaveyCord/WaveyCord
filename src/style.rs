//! Writes the styles of Discord's elements.
pub use crate::engine::find::style::Style;

pub const ALIGN_CENTER: u8 = 4;
pub const JUSTIFY_CENTER: u8 = 4;
const ABSOLUTE: u8 = 1;
/// All of the parent, as a `Length`.
const FULL: u64 = 0x3F80_0000_0000_0002;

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

    pub fn padding_right(&self, rems: f32) {
        self.lengths(self.at.padding + 8, 1, rems);
    }

    /// At the parent's bottom, over what else is there.
    pub fn over_bottom(&self) {
        self.put(self.at.position, ABSOLUTE);
        self.lengths(self.at.inset + 2 * 8, 2, 0.0);
    }

    pub fn least_height(&self, rems: f32) {
        self.lengths(self.at.min_size + 8, 1, rems);
    }

    pub fn tall(&self, rems: f32) {
        self.lengths(self.at.size + 8, 1, rems);
    }

    /// Has the text inside lean.
    pub fn italic(&self) {
        const ITALIC: u8 = 1;
        self.put(self.at.font_style, ITALIC);
    }

    /// The same room on every side.
    pub fn padding(&self, rems: f32) {
        self.lengths(self.at.padding, 4, rems);
    }

    /// A thin line all around, or only on top.
    pub fn outline(&self, all: bool) {
        for side in 0..if all { 4 } else { 1 } {
            self.put(
                self.at.border_widths + side * 8,
                u64::from(1f32.to_bits()) << 32,
            );
        }
    }

    pub fn rounded(&self, rems: f32) {
        self.lengths(self.at.corner_radii, 4, rems);
    }

    /// As wide as the parent.
    pub fn full_width(&self) {
        self.put(self.at.size, FULL);
    }

    /// Covers the parent.
    pub fn cover(&self) {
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

    /// As wide as the parent, however long the content.
    pub fn shrinkable(&self) {
        self.full_width();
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
