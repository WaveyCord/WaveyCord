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

impl Style {
    /// Of a style itself, which nodes give.
    ///
    /// # Safety
    /// `style` is a live style of Discord's.
    pub unsafe fn refine(&self, style: *mut u8) -> Option<Pen<'_>> {
        (!style.is_null()).then_some(Pen {
            at: self,
            ptr: style,
        })
    }
}

/// `color`, as `0xRRGGBBAA`, by hue, saturation, lightness and opacity, each up to 1.
fn hsla(color: u32) -> [f32; 4] {
    let [r, g, b, a] = color.to_be_bytes().map(|part| f32::from(part) / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let (sum, range) = (most + least, most - least);
    let lightness = sum / 2.0;
    if range == 0.0 {
        return [0.0, 0.0, lightness, a];
    }
    let saturation = if lightness < 0.5 {
        range / sum
    } else {
        range / (2.0 - sum)
    };
    let sixth = if most == r {
        ((g - b) / range).rem_euclid(6.0)
    } else if most == g {
        (b - r) / range + 2.0
    } else {
        (r - g) / range + 4.0
    };
    [sixth / 6.0, saturation, lightness, a]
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

    pub fn padding_bottom(&self, rems: f32) {
        self.lengths(self.at.padding + 2 * 8, 1, rems);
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

    /// One color, as `0xRRGGBBAA`.
    pub fn background(&self, color: u32) {
        // One color, that color, then what only gradients have.
        self.put(self.at.background, 0u64);
        self.put(self.at.background + 8, hsla(color));
        self.put(self.at.background + 8 + 16, [0u64; 6]);
    }

    /// As `0xRRGGBBAA`.
    pub fn border_color(&self, color: u32) {
        self.put(self.at.border_color, 1u32);
        self.put(self.at.border_color + 4, hsla(color));
    }

    pub fn rounded(&self, rems: f32) {
        self.lengths(self.at.corner_radii, 4, rems);
    }

    /// A thin line on the left.
    pub fn outline_left(&self) {
        self.pixels(self.at.border_widths + 3 * 8, 1.0);
    }

    /// Takes no room, nor shows.
    pub fn gone(&self) {
        const NONE: u8 = 3;
        self.put(self.at.display, NONE);
    }

    /// Has what is in it be in the middle of its height.
    pub fn middle(&self) {
        const FLEX: u8 = 1;
        self.put(self.at.display, FLEX);
        self.align_items(ALIGN_CENTER);
    }

    /// Has what is in it be at the right.
    pub fn to_the_right(&self) {
        const END: u8 = 1;
        self.put(self.at.justify_content, END);
    }

    /// The color of the text in it, as `0xRRGGBBAA`.
    pub fn text_color(&self, color: u32) {
        self.put(self.at.text_color, 1u32);
        self.put(self.at.text_color + 4, hsla(color));
    }

    /// A background, unless there is one.
    pub fn stripe(&self, color: u32) {
        /// What a background starts with where it is one color.
        const PLAIN: u64 = 0;
        // SAFETY: the first word of the style's background.
        let kind = unsafe {
            self.ptr
                .add(self.at.background)
                .cast::<u64>()
                .read_unaligned()
        };
        if kind != PLAIN {
            self.background(color);
        }
    }

    /// A thin line below.
    pub fn outline_bottom(&self) {
        self.pixels(self.at.border_widths + 2 * 8, 1.0);
    }

    /// Of the window, so with the zoom in them.
    pub fn tall_pixels(&self, pixels: f32) {
        self.pixels(self.at.size + 8, pixels);
    }

    /// As wide as it is tall.
    pub fn square_rems(&self, rems: f32) {
        self.lengths(self.at.size, 2, rems);
    }

    pub fn wide(&self, rems: f32) {
        self.lengths(self.at.size, 1, rems);
    }

    pub fn start(&self) -> *mut u8 {
        self.ptr
    }

    /// As wide as `length` says, one of Discord's own.
    pub fn width(&self, length: u64) {
        self.put(self.at.size, length);
    }

    /// As wide as the parent.
    pub fn full_width(&self) {
        self.put(self.at.size, FULL);
    }

    /// At the left of the parent, over what is there, and as tall.
    pub fn over_left(&self) {
        self.put(self.at.position, ABSOLUTE);
        self.lengths(self.at.inset, 1, 0.0);
        self.lengths(self.at.inset + 2 * 8, 2, 0.0);
    }

    fn pixels(&self, at: usize, pixels: f32) {
        self.put(at, u64::from(pixels.to_bits()) << 32);
    }

    /// As wide as it is tall. These are of the window, so with the zoom in them.
    pub fn square_pixels(&self, pixels: f32) {
        self.pixels(self.at.size, pixels);
        self.pixels(self.at.size + 8, pixels);
    }

    pub fn gap_pixels(&self, pixels: f32) {
        self.pixels(self.at.gap, pixels);
    }

    pub fn padding_left_pixels(&self, pixels: f32) {
        self.pixels(self.at.padding + 3 * 8, pixels);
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

#[cfg(test)]
mod tests {
    use super::hsla;

    #[test]
    fn colors_are_told_by_their_hue() {
        let near = |color, expected: [f32; 4]| {
            let found = hsla(color);
            let close = found
                .iter()
                .zip(expected)
                .all(|(a, b)| (a - b).abs() < 0.005);
            assert!(close, "{color:x}: {found:?}");
        };
        near(0xFF00_00FF, [0.0, 1.0, 0.5, 1.0]);
        near(0x00FF_00FF, [1.0 / 3.0, 1.0, 0.5, 1.0]);
        near(0x0000_FF80, [2.0 / 3.0, 1.0, 0.5, 0.502]);
        near(0x8080_80FF, [0.0, 0.0, 0.502, 1.0]);
        near(0xE782_8430, [0.997, 0.678, 0.708, 0.188]);
    }
}
