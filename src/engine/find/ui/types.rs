//! What is found.
use crate::engine::find::{inline::Inline, style::Style};
use serde::{Deserialize, Serialize};

/// More than a `Div` takes, which is checked, and more than any other builder's
/// type does.
pub const DIV: usize = 0x100;

pub const SCRATCH: usize = 0x800;

pub const ANY_ELEMENT: usize = 0x20;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ui {
    /// A `&Location`, which builders take to say who called them.
    pub caller: usize,
    pub div_new: usize,
    pub div_flex: usize,
    pub div_flex_col: usize,
    pub div_child_div: usize,
    pub div_into_any: usize,
    /// `push(&mut children, element)`, and where a `Div` keeps its children.
    pub push: usize,
    pub children: usize,
    /// `text(out, style: u32, &string, &Location) -> out`, Mana's text, and the style
    /// that a row's title has.
    pub text_styled: usize,
    pub title: u32,
    /// `muted(out, &string) -> out`, the same for its description.
    pub text_muted: usize,
    /// `Div::child::<Text>(out, &mut parent, &mut text) -> out`.
    pub child_text: usize,
    /// These three only add to a page, which does without what is not found.
    pub style: Option<Style>,
    pub listen: Option<Listen>,
    pub controls: Option<Controls>,
    pub paint: Option<Paint>,
    pub inline: Option<Inline>,
}

/// How Discord paints a box, and some of its theme's colors, as `0xRRGGBBAA`. All are
/// see-through, which suits light themes and dark ones.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Paint {
    /// `background(out, div, color) -> out`, and the same for its border.
    pub background: usize,
    pub border: usize,
    pub surface: u32,
    pub outline: u32,
    /// Laid over what is behind a modal.
    pub scrim: u32,
}

/// How to listen for presses on a `Div`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Listen {
    /// Where a `Div`'s `Interactivity` has its `Vec` of mouse-down listeners.
    pub listeners: usize,
    /// Makes room in that `Vec` for one more.
    pub grow: usize,
    /// `is_hovered(&Hitbox, &Window) -> bool`.
    pub hovered: usize,
}

/// Discord's button, the settings row that holds one, and its switch.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Controls {
    /// `Button::new(out, id, length, &label) -> out`.
    pub button_new: usize,
    /// The button's `Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>`.
    pub on_click: usize,
    /// `Div::child::<Button>(out, &mut parent, &mut button) -> out`.
    pub child: usize,
    /// `SwitchIndicator::into_any(out, &mut switch, &Location) -> out`.
    pub switch_into_any: usize,
    pub looks: Option<Looks>,
}

/// How a button keeps its looks.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Looks {
    /// Its `Option<IconName>` (`u16`, `0xFFFF` for none), followed by `icon_only: bool`.
    pub icon: usize,
    /// A byte each: which style it has, and which of three sizes.
    pub style: usize,
    pub size: usize,
    /// Whether it has a background of its own, a `u32`, then the three colors of
    /// that: at rest, hovered and pressed. Its border's come right after.
    pub background: usize,
    /// A `u32` for the size of its icon, out of Mana's own.
    pub icon_size: usize,
}

/// From one `u32` that tells whether a button has colors of its own to the next.
pub const COLORS: usize = 0x10;
