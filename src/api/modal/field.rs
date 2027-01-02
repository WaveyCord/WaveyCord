//! Text fields, which keep what is typed.
use super::{Context, Modals, Prompt, SYMBOLS, dialog::show};
use crate::{api::messages::ViewId, engine::find::modal::Field, ui::AnyElement};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::c_void,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering, fence},
    },
};

/// An `Entity<FieldState>`.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub(super) struct Entity {
    pub(in crate::api) id: ViewId,
    pub(in crate::api) rest: [u64; 3],
}

#[repr(C)]
pub(super) struct RawString {
    pub(in crate::api) cap: usize,
    pub(in crate::api) ptr: *const u8,
    pub(in crate::api) len: usize,
}

thread_local! {
    pub(super) static OPEN: RefCell<Option<Prompt>> = const { RefCell::new(None) };
    /// Whether the field still has to be given the prompt's value.
    pub(super) static FILL: Cell<bool> = const { Cell::new(false) };
    /// The dialog's field, made once and kept.
    pub(super) static FIELD: Cell<Option<Entity>> = const { Cell::new(None) };
    /// The fields on our page, likewise, by their names.
    pub(super) static FIELDS: RefCell<HashMap<String, Entity>> = RefCell::default();
    /// The view of User Settings.
    pub(super) static VIEW: Cell<Option<ViewId>> = const { Cell::new(None) };
    /// Whether the press being dispatched was on the dialog itself.
    pub(super) static ON_CARD: Cell<bool> = const { Cell::new(false) };
}

/// The text field, given the prompt's value when the dialog opens.
pub(super) unsafe fn input(
    symbols: &Modals,
    prompt: &Prompt,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<AnyElement> {
    let found = &symbols.field;
    unsafe {
        let field = field(found, &FIELD, window, app)?;
        if FILL.replace(false) {
            fill(found, &field, &prompt.value, app);
        }
        Some(show(found, &field, None))
    }
}

/// The text field that is kept as `name`, and what is typed in it. It starts with
/// `value`.
///
/// # Safety
/// `window` and `app` are null or live, on the render thread.
pub unsafe fn kept_field(
    name: &str,
    value: &str,
    label: Option<&'static str>,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<(AnyElement, String)> {
    let found = &SYMBOLS.get()?.field;
    let known = FIELDS.with_borrow(|fields| fields.get(name).copied());
    unsafe {
        let field = match known {
            Some(field) => field,
            None => {
                let field = make_field(found, window, app)?;
                FIELDS.with_borrow_mut(|fields| fields.insert(name.to_owned(), field));
                fill(found, &field, value, app);
                field
            }
        };
        let typed = text(found, field, app)?;
        Some((show(found, &field, label), typed))
    }
}

/// Puts `value` in the field that is kept as `name`, if there is one yet.
///
/// # Safety
/// `app` is null or live, on the render thread.
pub unsafe fn refill(name: &str, value: &str, app: *mut c_void) {
    let field = FIELDS.with_borrow(|fields| fields.get(name).copied());
    if let (Some(field), Some(symbols), false) = (field, SYMBOLS.get(), app.is_null()) {
        unsafe { fill(&symbols.field, &field, value, app) };
    }
}

/// The field kept in `slot`, made the first time. It is kept for good, so it stays
/// in the app's map.
pub(super) unsafe fn field(
    found: &Field,
    slot: &'static std::thread::LocalKey<Cell<Option<Entity>>>,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<Entity> {
    if let Some(field) = slot.get() {
        return Some(field);
    }
    let field = unsafe { make_field(found, window, app)? };
    slot.set(Some(field));
    Some(field)
}

pub(super) unsafe fn make_field(
    found: &Field,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<Entity> {
    if window.is_null() || app.is_null() {
        return None;
    }
    let mut field = Entity {
        id: (0, 0),
        rest: [0; 3],
    };
    // SAFETY: on the render thread with the live window and app.
    unsafe {
        let new = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut Entity, *mut c_void, *mut c_void) -> *mut Entity,
        >(found.new);
        new(&mut field, app, window);
    }
    Some(field)
}

/// What [`set_value`] gives the field.
#[repr(C)]
pub(super) struct Fill<'a> {
    pub(in crate::api) fields: &'a Field,
    pub(in crate::api) field: *const Entity,
    pub(in crate::api) text: *const RawString,
}

pub(super) unsafe fn fill(fields: &Field, field: &Entity, text: &str, app: *mut c_void) {
    const NAME: &str = "FieldState";
    static VTABLE: OnceLock<[usize; 6]> = OnceLock::new();
    let call = set_value as *const () as usize;
    let vtable = VTABLE.get_or_init(|| [0, size_of::<Fill<'_>>(), 8, call, call, call]);
    let text = RawString {
        cap: text.len(),
        ptr: text.as_ptr(),
        len: text.len(),
    };
    let mut fill = Fill {
        fields,
        field,
        text: &raw const text,
    };
    // SAFETY: leases the field and calls `set_value` before it returns.
    unsafe {
        let update = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(
                *mut c_void,
                *const Entity,
                *const u8,
                usize,
                *mut c_void,
                *const [usize; 6],
            ),
        >(fields.update);
        update(
            app,
            field,
            NAME.as_ptr(),
            NAME.len(),
            (&raw mut fill).cast(),
            vtable,
        );
    }
}

/// The closure `update_entity_dyn` calls with the leased field and the app.
pub(super) unsafe extern "C" fn set_value(
    fill: *const Fill<'_>,
    state: *mut c_void,
    _any: *const c_void,
    app: *mut c_void,
) {
    unsafe {
        let fill = &*fill;
        let fields = fill.fields;
        let mut cx = Context {
            app,
            weak: Entity {
                id: (0, 0),
                rest: [0; 3],
            },
        };
        let downgrade = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut Entity, *const Entity) -> *mut Entity,
        >(fields.downgrade);
        downgrade(&mut cx.weak, fill.field);
        let set = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut c_void, *const RawString, *mut Context),
        >(fields.set);
        set(state, fill.text, &mut cx);
        let drop_weak =
            crate::engine::patch::fn_at::<unsafe extern "C" fn(*mut c_void)>(fields.drop_weak);
        drop_weak((&raw mut cx.weak).byte_add(size_of::<usize>()).cast());
    }
}

/// The field's text, from a listener's live `app`.
pub(super) unsafe fn text(fields: &Field, field: Entity, app: *mut c_void) -> Option<String> {
    if app.is_null() {
        return None;
    }
    // SAFETY: the kept entity is in this app's map. A `SharedString` opens with
    // a tag: its inline length, static, or an `Arc<str>` we now own a count of.
    unsafe {
        let get = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut c_void, u32, u32) -> *mut c_void,
        >(fields.state);
        let state = get(app.byte_add(fields.entities), field.id.0, field.id.1);
        if state.is_null() {
            return None;
        }
        let text_get = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut [usize; 3], *const c_void, *mut c_void),
        >(fields.get);
        let mut string = [0_usize; 3];
        text_get(&mut string, state, app);
        let tag = string[0].to_le_bytes()[0];
        let bytes = match tag {
            0..=0x17 => {
                std::slice::from_raw_parts((&raw const string).cast::<u8>().add(1), tag.into())
            }
            0x18 => std::slice::from_raw_parts(string[1] as *const u8, string[2]),
            0x19 => std::slice::from_raw_parts((string[1] as *const u8).add(16), string[2]),
            _ => return None,
        };
        let text = String::from_utf8_lossy(bytes).into_owned();
        if tag == 0x19 && (*(string[1] as *const AtomicUsize)).fetch_sub(1, Ordering::Release) == 1
        {
            fence(Ordering::Acquire);
            let drop_slow =
                crate::engine::patch::fn_at::<unsafe extern "C" fn(*mut usize)>(fields.free_text);
            drop_slow(&raw mut string[1]);
        }
        Some(text)
    }
}
