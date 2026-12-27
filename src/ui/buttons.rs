//! Mana's buttons, icons and switches.
use super::{
    boxes::{AnyElement, Div, element, push_any, styled},
    handlers::Handler,
    strings::SharedString,
    symbols::{ComponentFn, SYMBOLS, scale},
};
use crate::engine::find::inline::EXACT;
use crate::{
    engine::find::{
        inline,
        ui::{self as layout, Looks, Ui as Symbols},
    },
    style::Style,
};
use std::ffi::c_void;

/// Room for a Mana component before it goes into an element.
#[repr(C, align(16))]
pub struct Button(pub(super) [u8; layout::SCRATCH]);

/// Mana's `SwitchIndicator`, whose id is a named `ElementId`.
#[repr(C)]
pub(super) struct Switch {
    pub(crate) id_kind: u64,
    pub(crate) id: SharedString,
    pub(crate) unused: u64,
    /// `Option<bool>`, `2` where the switch tells for itself.
    pub(crate) hovered: u8,
    pub(crate) checked: bool,
    pub(crate) disabled: bool,
    pub(crate) animated: bool,
    pub(crate) padding: [u8; 4],
}

/// Discord's button, running `handler` when clicked.
pub fn button(id: &'static str, label: &'static str, handler: &'static Handler) -> Option<Button> {
    let controls = SYMBOLS.get()?.controls.as_ref()?;
    let mut button = Button([0; layout::SCRATCH]);
    // SAFETY: the builder fills a buffer larger than its button, whose handler
    // starts empty at the located offset.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Button, *const u8, usize, *const SharedString) -> *mut Button,
        >(controls.button_new)(
            &mut button,
            id.as_ptr(),
            id.len(),
            &SharedString::new(label),
        );
        button
            .0
            .as_mut_ptr()
            .add(controls.on_click)
            .cast::<[usize; 2]>()
            .write_unaligned(handler.boxed());
    }
    Some(button)
}

/// Which of Mana's looks a button has.
#[derive(Clone, Copy)]
#[repr(u8)]
pub(super) enum Look {
    Primary = 0,
    Secondary = 1,
    /// Only its icon shows.
    Bare = 8,
}

/// Gives `button` a look, the middle one of Mana's three sizes, and an icon of 24 pixels.
pub(super) fn dressed(looks: &Looks, mut button: Button, look: Look) -> Button {
    const MIDDLE: u8 = 1;
    const ICON: u32 = 3;
    let start = button.0.as_mut_ptr();
    // SAFETY: the located fields of a button that is ours.
    unsafe {
        start.add(looks.style).write(look as u8);
        start.add(looks.size).write(MIDDLE);
        start
            .add(looks.icon_size)
            .cast::<u32>()
            .write_unaligned(ICON);
    }
    button
}

/// Has a `button` of Discord's be of the smallest of Mana's sizes.
///
/// # Safety
/// It is a live one, which is not in an element yet.
pub unsafe fn shrink(button: *mut Button) {
    const SMALL: u8 = 0;
    let looks = SYMBOLS
        .get()
        .and_then(|it| it.controls.as_ref()?.looks.as_ref());
    if let Some(looks) = looks {
        // SAFETY: the located field of it.
        unsafe { button.cast::<u8>().add(looks.size).write(SMALL) };
    }
}

/// `button` with no background or border, even while it is hovered or pressed: only
/// its icon changes color then.
pub(super) fn plain(looks: &Looks, mut button: Button) -> Button {
    let start = button.0.as_mut_ptr();
    for at in [looks.background, looks.background + layout::COLORS] {
        // SAFETY: the located fields of a button that is ours.
        unsafe {
            start
                .add(at)
                .cast::<[u32; 4]>()
                .write_unaligned([1, 0, 0, 0])
        };
    }
    button
}

/// Discord's button for the Mana icon `name`, which only shows more on hover.
pub(super) fn icon_button(
    id: &'static str,
    name: &str,
    label: &'static str,
    handler: &'static Handler,
) -> Option<Button> {
    let controls = SYMBOLS.get()?.controls.as_ref()?;
    let looks = controls.looks.as_ref()?;
    let icon = crate::api::mana_icon(name)?;
    let mut button = Button([0; layout::SCRATCH]);
    // SAFETY: as for `button`, which this one starts out as.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(
                *mut Button,
                *const u8,
                usize,
                u32,
                *const SharedString,
            ) -> *mut Button,
        >(looks.icon_new)(
            &mut button,
            id.as_ptr(),
            id.len(),
            u32::from(icon),
            &SharedString::new(label),
        );
        button
            .0
            .as_mut_ptr()
            .add(controls.on_click)
            .cast::<[usize; 2]>()
            .write_unaligned(handler.boxed());
    }
    Some(dressed(looks, button, Look::Bare))
}

/// The Mana icon `name`, `size` pixels large before the zoom and in `color`, as `0xRRGGBBAA`.
pub(super) fn icon(symbols: &Symbols, name: &str, size: f32, color: u32) -> Option<AnyElement> {
    use inline::icon as at;
    let make = symbols.inline.as_ref()?.icon_into_any;
    let name = crate::api::icon(name)?;
    let mut icon = Button([0; layout::SCRATCH]);
    let mut out = AnyElement::empty();
    // SAFETY: fills in all that Discord does, in a buffer larger than an icon, which
    // the builder then moves.
    unsafe {
        let start = icon.0.as_mut_ptr();
        start.add(at::ID).cast::<u64>().write_unaligned(u64::MAX);
        start
            .add(at::COLORS)
            .cast::<[u32; 2]>()
            .write_unaligned([1, color]);
        start
            .add(at::SIZE)
            .cast::<u32>()
            .write_unaligned(at::CUSTOM);
        start
            .add(at::SIZE + 4)
            .cast::<f32>()
            .write_unaligned(size * scale());
        start.add(at::EXTRA).write(0xff);
        start
            .add(at::SCALE)
            .cast::<[f32; 2]>()
            .write_unaligned([1.0_f32, 0.0]);
        start.add(at::NAME).cast::<u16>().write_unaligned(name);
        start.add(at::MIRRORS).write(0);
        std::mem::transmute::<usize, ComponentFn>(make)(
            &mut out,
            &mut icon,
            symbols.caller as *const c_void,
        );
    }
    Some(out)
}

/// How a text button looks.
#[derive(Clone, Copy)]
pub(super) enum Label {
    /// As a link, in the style of muted text around it.
    Link,
    /// In 14 pixels and a color of its own, as `0xRRGGBBAA`.
    Small(u32),
}

/// Mana's button that is only its label.
pub(super) fn text_button(
    symbols: &Symbols,
    id: &'static str,
    label: &'static str,
    look: Label,
    handler: &'static Handler,
) -> Option<AnyElement> {
    let inline = symbols.inline.as_ref()?;
    let mut button = Button([0; layout::SCRATCH]);
    let mut out = AnyElement::empty();
    // SAFETY: as for `button`: its handler starts empty at the located offset, and the
    // style is one that Discord's text has.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Button, *const u8, usize, *const SharedString) -> *mut Button,
        >(inline.link_new)(
            &mut button,
            id.as_ptr(),
            id.len(),
            &SharedString::new(label),
        );
        let start = button.0.as_mut_ptr();
        start
            .add(inline.link_click)
            .cast::<[usize; 2]>()
            .write_unaligned(handler.boxed());
        start
            .add(inline.link_text)
            .cast::<u16>()
            .write_unaligned(inline.muted);
        if let Label::Small(color) = look {
            start.cast::<[u32; 2]>().write_unaligned([EXACT, color]);
        }
        std::mem::transmute::<usize, ComponentFn>(inline.link_into_any)(
            &mut out,
            &mut button,
            symbols.caller as *const c_void,
        );
    }
    Some(out)
}

/// A box that is as large as the `button` in it.
pub(super) fn holding(symbols: &Symbols, style: &Style, mut button: Button) -> Option<Div> {
    let controls = symbols.controls.as_ref()?;
    let mut holder = Div([0; layout::DIV]);
    let mut parent = styled(style, element(symbols), |pen| pen.no_shrink());
    // SAFETY: Discord's own builder, which moves both.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Div, *mut Div, *mut Button) -> *mut Div,
        >(controls.child)(&mut holder, &mut parent, &mut button);
    }
    Some(holder)
}

/// Discord's switch. It only shows a state, so what holds it takes the clicks.
pub(super) fn switch(
    symbols: &Symbols,
    style: &Style,
    id: &'static str,
    on: bool,
    disabled: bool,
) -> Div {
    let mut holder = styled(style, element(symbols), |pen| pen.no_shrink());
    let Some(controls) = &symbols.controls else {
        return holder;
    };
    let mut switch = Switch {
        id_kind: 2,
        id: SharedString::new(id),
        unused: 0,
        hovered: 2,
        checked: on,
        disabled,
        animated: true,
        padding: [0; 4],
    };
    let mut element = AnyElement::empty();
    // SAFETY: moves the switch into an element; the location is any static one.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut AnyElement, *mut Switch, *const c_void) -> *mut AnyElement,
        >(controls.switch_into_any)(
            &mut element, &mut switch, symbols.caller as *const c_void
        );
        push_any(symbols, &mut holder, &raw mut element);
    }
    holder
}
