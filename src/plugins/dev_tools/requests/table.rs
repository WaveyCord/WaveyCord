//! The list of requests: its columns in the order that they matter in, on dense and striped
//! lines, where what failed is red. All in it still is made by Discord.
use super::{
    columns::{
        AddFn, COLOR_FAILED, HEAD_HEIGHT, NUMBER, REM, ROW_HEIGHT, STATE, STRIPE, arranged, moved,
        put,
    },
    name::{failed, name},
};
use crate::{
    engine::patch::{Patch, call, function, keep},
    plugins::dev_tools::{
        find::{COLUMNS, Table, table},
        patch::enabled,
    },
    ui::{self, Div, SharedString},
};
use std::{cell::RefCell, ffi::c_void, sync::OnceLock};

type TextFn =
    unsafe extern "C" fn(*mut Div, *const c_void, u32, *mut SharedString, f32) -> *mut Div;
type StatusFn = unsafe extern "C" fn(*mut SharedString, *const c_void) -> *mut SharedString;
type RowsFn = unsafe extern "C" fn(usize, f32) -> usize;
type FreeFn = unsafe extern "C" fn(*mut *const u8);

static HEAD: OnceLock<TextFn> = OnceLock::new();
static CELL: OnceLock<TextFn> = OnceLock::new();
static STATUS: OnceLock<StatusFn> = OnceLock::new();
static ROWS: OnceLock<RowsFn> = OnceLock::new();
static FREE: OnceLock<FreeFn> = OnceLock::new();
static ADD_HEAD: [OnceLock<AddFn>; COLUMNS] = [const { OnceLock::new() }; COLUMNS];
static ADD_CELL: [OnceLock<AddFn>; COLUMNS] = [const { OnceLock::new() }; COLUMNS];
static SIZES: OnceLock<[usize; 2]> = OnceLock::new();

/// A line that is being made: its columns so far, and what is known of it.
#[derive(Default)]
struct Making {
    columns: Vec<Div>,
    number: u32,
    status: String,
    /// What cells are made with.
    look: Option<*const c_void>,
    /// The style of the first column's text, which has a color of its own.
    name: Option<*mut u8>,
}

thread_local! {
    static MAKING: RefCell<Making> = RefCell::default();
}

macro_rules! sites {
    ($slots:ident, $detour:ident, $field:ident, $($at:literal)*) => {
        [$(call(|found: &Table| found.$field[$at], &$slots[$at], $detour::<$at>)),*]
    };
}

const HEADS: [crate::engine::patch::Replacement<Table>; COLUMNS] =
    sites!(ADD_HEAD, head_added, heads, 0 1 2 3 4 5 6 7 8 9);
const CELLS: [crate::engine::patch::Replacement<Table>; COLUMNS] =
    sites!(ADD_CELL, cell_added, cells, 0 1 2 3 4 5 6 7 8 9);

pub(crate) static PATCH: Patch<Table> = Patch {
    name: "The columns of requests",
    find: |discord| table(discord.index),
    replacement: &{
        let [a, b, c, d, e, f, g, h, i, j] = HEADS;
        let [k, l, m, n, o, p, q, r, s, t] = CELLS;
        [
            a,
            b,
            c,
            d,
            e,
            f,
            g,
            h,
            i,
            j,
            k,
            l,
            m,
            n,
            o,
            p,
            q,
            r,
            s,
            t,
            function(|found| found.head, &HEAD, head_detour),
            function(|found| found.cell, &CELL, cell_detour),
            call(|found| found.status, &STATUS, status_detour),
            call(|found| found.rows, &ROWS, rows_detour),
            keep(|found| found.free, &FREE),
        ]
    },
    ready: |found| {
        let _ = SIZES.set(found.sizes);
        Ok(())
    },
    ..Patch::BASE
};

/// Has `text` be another one, and lets go of what it was.
unsafe fn change(text: *mut SharedString, to: &str) {
    // SAFETY: a live text that is given away to who calls this.
    unsafe {
        let before = text.replace(SharedString::new(ui::keep(to)));
        let_go(before);
    }
}

/// Lets go of a text of Discord's.
///
/// # Safety
/// It is a live one that was given away to who calls this.
pub(in super::super) unsafe fn let_go(mut text: SharedString) {
    let free = |shared| {
        if let Some(free) = FREE.get() {
            // SAFETY: as this expects it, once nobody else has it.
            unsafe { free(shared) };
        }
    };
    // SAFETY: as for this function.
    unsafe { text.release(free) };
}

unsafe extern "C" fn head_detour(
    out: *mut Div,
    app: *const c_void,
    wide: u32,
    text: *mut SharedString,
    width: f32,
) -> *mut Div {
    if wide == 0 && enabled() {
        unsafe { change(text, "Name") };
    }
    unsafe { HEAD.wait()(out, app, wide, text, width) }
}

unsafe extern "C" fn cell_detour(
    out: *mut Div,
    look: *const c_void,
    wide: u32,
    text: *mut SharedString,
    width: f32,
) -> *mut Div {
    if enabled() {
        // SAFETY: a live text, which goes into the cell.
        let says = unsafe { (*text).read() };
        MAKING.with_borrow_mut(|making| {
            making.look = Some(look);
            // The number is the first text with a width.
            if wide != 0 && making.columns.is_empty() {
                making.number = says.parse().unwrap_or(0);
            }
        });
        if wide == 0 {
            unsafe { change(text, name(&says)) };
        }
    }
    unsafe {
        CELL.wait()(out, look, wide, text, width);
        if wide == 0 && enabled() {
            MAKING.with_borrow_mut(|making| making.name = ui::style_of(out));
        }
    }
    out
}

/// The first thing that is made of a line, so nothing of the last may be left.
unsafe extern "C" fn status_detour(
    out: *mut SharedString,
    request: *const c_void,
) -> *mut SharedString {
    unsafe { STATUS.wait()(out, request) };
    // SAFETY: the text that it just made.
    let says = unsafe { (*out).read() };
    MAKING.with_borrow_mut(|making| {
        making.columns.clear();
        making.status = says;
    });
    out
}

unsafe extern "C" fn rows_detour(count: usize, height: f32) -> usize {
    const THEIRS: f32 = 28.0;
    let part = if enabled() {
        ROW_HEIGHT * REM / THEIRS
    } else {
        1.0
    };
    unsafe { ROWS.wait()(count, height * part) }
}

unsafe extern "C" fn head_added<const AT: usize>(
    out: *mut c_void,
    heads: *mut c_void,
    head: *mut Div,
) -> *mut c_void {
    let (add, Some(&[size, _])) = (ADD_HEAD[AT].wait(), SIZES.get()) else {
        return unsafe { ADD_HEAD[AT].wait()(out, heads, head) };
    };
    unsafe {
        let Some(columns) = collected::<AT>(head) else {
            return if enabled() {
                moved(out, heads, size)
            } else {
                add(out, heads, head)
            };
        };
        let line = arranged(columns, HEAD_HEIGHT, |_| {});
        put(out, heads, line, *add, size);
        ui::restyle(out.cast(), |pen| {
            pen.tall(HEAD_HEIGHT);
            pen.background(STRIPE);
        });
    }
    out
}

unsafe extern "C" fn cell_added<const AT: usize>(
    out: *mut c_void,
    row: *mut c_void,
    cell: *mut Div,
) -> *mut c_void {
    let (add, Some(&[_, size])) = (ADD_CELL[AT].wait(), SIZES.get()) else {
        return unsafe { ADD_CELL[AT].wait()(out, row, cell) };
    };
    unsafe {
        let Some(mut columns) = collected::<AT>(cell) else {
            return if enabled() {
                moved(out, row, size)
            } else {
                add(out, row, cell)
            };
        };
        let (number, status, look, name) = MAKING.with_borrow_mut(|making| {
            let name = making.name.take();
            (making.number, making.status.clone(), making.look, name)
        });
        let failed = failed(&status);
        if let Some(name) = name.filter(|_| failed) {
            // SAFETY: that of a text in the first column, which is not drawn yet.
            ui::restyle_line(name.cast(), |pen| pen.text_color(COLOR_FAILED));
        }
        // Discord's own is a badge, which goes out of sight with the rest.
        if let (Some(look), Some(make)) = (look, CELL.get()) {
            let mut plain = Div::room();
            let mut text = SharedString::new(ui::keep(&status));
            make(&raw mut plain, look, 1, &raw mut text, 1.0);
            let badge = std::mem::replace(&mut columns[STATE], plain);
            columns.push(badge);
        }
        let line = arranged(columns, ROW_HEIGHT, |pen| {
            if failed {
                pen.text_color(COLOR_FAILED);
            }
        });
        put(out, row, line, *add, size);
        ui::restyle_line(out, |pen| {
            pen.tall(ROW_HEIGHT);
            if number % 2 == 1 {
                pen.stripe(STRIPE);
            }
        });
    }
    out
}

/// Keeps a column until the last is there, and gives all of them then.
unsafe fn collected<const AT: usize>(column: *mut Div) -> Option<Vec<Div>> {
    if !enabled() {
        return None;
    }
    MAKING.with_borrow_mut(|making| {
        if AT == NUMBER {
            making.columns.clear();
        }
        // SAFETY: it is given away, and in more room than it takes.
        making.columns.push(unsafe { column.read() });
        (AT + 1 == COLUMNS && making.columns.len() == COLUMNS)
            .then(|| std::mem::take(&mut making.columns))
    })
}
