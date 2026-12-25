//! Our own icons. Each is a square drawing in black, which takes the color it is shown in.

/// An icon by the name that plugins use it by.
pub(super) struct Shape {
    pub(super) name: &'static str,
    /// What Discord asks for its drawing by.
    pub(super) path: &'static str,
    pub(super) drawing: &'static str,
    /// The Mana icon that comes closest, for where ours cannot be shown.
    pub(super) stand_in: &'static str,
}

macro_rules! shapes {
    ($($name:literal $file:literal $stand_in:literal,)*) => {
        &[$(Shape {
            name: $name,
            path: concat!("waveycord/", $file),
            drawing: include_str!(concat!("shapes/", $file)),
            stand_in: $stand_in,
        }),*]
    };
}

pub(super) static SHAPES: &[Shape] = shapes! {
    "waveycord-translate" "translate.svg" "Language",
    "waveycord-image-visible" "image-visible.svg" "Eye",
    "waveycord-image-invisible" "image-invisible.svg" "EyeSlash",
    "waveycord-desktop" "desktop.svg" "Screen",
    "waveycord-web" "web.svg" "GlobeEarth",
    "waveycord-mobile" "mobile.svg" "MobilePhone",
    "waveycord-console" "console.svg" "GameController",
    "waveycord-vr" "vr.svg" "VrHeadset",
};
