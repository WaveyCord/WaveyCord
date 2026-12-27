//! What a line of the list of requests is made of, and what puts it together.
use crate::{
    style::Pen,
    ui::{self, Div},
};
use std::{cell::Cell, ffi::c_void, ptr};

pub(super) type AddFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut Div) -> *mut c_void;

/// The columns, as Discord makes them.
pub(super) const NUMBER: usize = 0;
const METHOD: usize = 1;
const ADDRESS: usize = 2;
pub(super) const STATE: usize = 3;
const TIME: usize = 4;
const SIZE: usize = 5;
const WATERFALL: usize = 6;
const INITIATOR: usize = 9;

/// Which of them show, in this order, and how wide each is in pixels. The first has what
/// the others leave. What else there is to say is in the details.
const SHOWN: [(usize, f32); 7] = [
    (ADDRESS, 0.0),
    (STATE, 56.0),
    (METHOD, 64.0),
    (INITIATOR, 96.0),
    (SIZE, 72.0),
    (TIME, 72.0),
    (WATERFALL, 200.0),
];

/// Both go with any theme, as they are see-through.
const LINE: u32 = 0x8080_803d;
pub(super) const STRIPE: u32 = 0x8080_8012;
pub(super) const COLOR_FAILED: u32 = 0xe46962ff;

/// In rems, each of which is that many pixels before the zoom.
pub(super) const HEAD_HEIGHT: f32 = 24.0 / REM;
pub(super) const ROW_HEIGHT: f32 = 21.0 / REM;
pub(super) const REM: f32 = 16.0;

thread_local! {
    /// Whether there is only room for the first column.
    static NARROW: Cell<bool> = const { Cell::new(false) };
}

/// Has only the first column show, next to the details of a request.
pub(super) fn narrow(narrow: bool) {
    NARROW.set(narrow);
}

/// Moves `size` bytes, as Discord would have with something in it.
pub(super) unsafe fn moved(out: *mut c_void, from: *const c_void, size: usize) -> *mut c_void {
    unsafe { ptr::copy_nonoverlapping(from.cast::<u8>(), out.cast::<u8>(), size) };
    out
}

/// The columns that show, in order, each as wide as it is to be and behind a thin line. The
/// others come after, out of sight: nothing else would let go of them.
pub(super) unsafe fn arranged(columns: Vec<Div>, height: f32, also: impl Fn(&Pen)) -> Vec<Div> {
    let narrow = NARROW.get();
    let mut columns = columns.into_iter().map(Some).collect::<Vec<_>>();
    let mut line = Vec::with_capacity(columns.len());
    for (place, &(column, width)) in SHOWN.iter().enumerate() {
        let Some(mut div) = columns[column].take() else {
            continue;
        };
        // SAFETY: live ones that are ours until they are added.
        unsafe {
            ui::restyle(&raw mut div, |pen| {
                if place > 0 {
                    pen.outline_left();
                    pen.border_color(LINE);
                    pen.wide(width / REM);
                }
                pen.tall(height);
                pen.middle();
                if [SIZE, TIME].contains(&column) {
                    pen.to_the_right();
                }
                if narrow && place > 0 {
                    pen.gone();
                }
                also(pen);
            });
        }
        line.push(div);
    }
    for mut div in columns.into_iter().flatten() {
        unsafe { ui::restyle(&raw mut div, |pen| pen.gone()) };
        line.push(div);
    }
    line
}

/// Adds all of `line` to `parent`, which takes `size` bytes, and has it be in `out`.
pub(super) unsafe fn put(
    out: *mut c_void,
    parent: *mut c_void,
    line: Vec<Div>,
    add: AddFn,
    size: usize,
) {
    let mut from = vec![0u128; size.div_ceil(16)];
    let mut to = vec![0u128; size.div_ceil(16)];
    // SAFETY: as much room as each takes, between which it moves.
    unsafe {
        moved(from.as_mut_ptr().cast(), parent, size);
        for mut div in line {
            add(
                to.as_mut_ptr().cast(),
                from.as_mut_ptr().cast(),
                &raw mut div,
            );
            std::mem::swap(&mut from, &mut to);
        }
        moved(out, from.as_ptr().cast(), size);
    }
}
