//! What plugins give and get.
use crate::api::{App, theme::Tint};

/// A message, as Discord's own serializer writes it.
pub struct Message {
    pub id: u64,
    pub json: serde_json::Value,
}

/// How a button looks on one message.
pub struct Look {
    /// The name of a Mana icon, like `Eye`.
    pub icon: &'static str,
    pub label: &'static str,
}

/// A button in the toolbar over a hovered message.
#[derive(Clone, Copy)]
pub struct Button {
    /// Unique among buttons.
    pub id: &'static str,
    /// How it looks, or `None` on messages without it.
    pub look: fn(&Message) -> Option<Look>,
    pub click: fn(&Message, &App),
}

/// Lines of muted text below a message.
pub struct Accessory {
    /// Kept with [`ui::keep`] where it is made up.
    pub text: &'static str,
    /// The name of a Mana icon before the text.
    pub icon: Option<&'static str>,
    pub place: Place,
    pub italic: bool,
    /// A line of its own below it.
    pub link: Option<Link>,
    /// Whether it is about to change, so the message draws again and again.
    pub changing: bool,
}

/// A line with a link in it, in Discord's own look.
pub struct Link {
    /// What is before the link and after it.
    pub around: [&'static str; 2],
    pub label: &'static str,
    pub press: Press,
}

/// Runs with the message's id.
pub type Press = fn(u64, &App);

/// Where a line of an [`Accessory`] goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Right below the message.
    Below,
    /// Half a line below the message.
    Apart,
    /// On the message's last line, which is empty: Discord keeps a message that
    /// shows nothing one line tall.
    Within,
}

/// Gives the text below a message, if any.
pub type Accessories = fn(&Message) -> Option<Accessory>;

/// Whether a message goes without its components.
pub type Strip = fn(&Message) -> bool;

/// How a message looks other than usual.
#[derive(Clone, Copy, Default)]
pub struct Colors {
    /// Colors of the theme to draw it with.
    pub tint: Option<Tint>,
    /// What to lay behind it, as `0xRRGGBBAA`.
    pub background: Option<u32>,
}

pub type Restyle = fn(&Message) -> Colors;
