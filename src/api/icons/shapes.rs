//! Our own icons. Each is a square drawing in black, which takes the color it is shown in.

/// An icon by the name that plugins use it by.
pub(super) struct Shape {
    pub(super) name: &'static str,
    /// What Discord asks for its drawing by.
    pub(super) path: &'static str,
    pub(super) drawing: &'static str,
}

macro_rules! shapes {
    ($($name:literal $file:literal,)*) => {
        &[$(Shape {
            name: $name,
            path: concat!("waveycord/", $file),
            drawing: include_str!(concat!("shapes/", $file)),
        }),*]
    };
}

pub(super) static SHAPES: &[Shape] = shapes! {
    "waveycord-translate" "translate.svg",
    "waveycord-image-visible" "image-visible.svg",
    "waveycord-image-invisible" "image-invisible.svg",
    "waveycord-desktop" "desktop.svg",
    "waveycord-web" "web.svg",
    "waveycord-mobile" "mobile.svg",
    "waveycord-console" "console.svg",
    "waveycord-vr" "vr.svg",
};
