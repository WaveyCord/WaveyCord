//! An icon for each platform.
use super::presence::Platforms;
use crate::api::decorations::Sign;

/// An icon for each platform, in the color of the status there.
pub(super) fn signs(platforms: &Platforms) -> Vec<Sign> {
    let sign = |(platform, status): (&String, &String)| {
        let (icon, size) = match platform.as_str() {
            "web" => ("waveycord-web", 20.0),
            "mobile" => ("waveycord-mobile", 17.0),
            "embedded" => ("waveycord-console", 20.0),
            "vr" => ("waveycord-vr", 20.0),
            _ => ("waveycord-desktop", 20.0),
        };
        let color = match status.as_str() {
            "online" => "icon-status-online",
            "idle" => "icon-status-idle",
            "dnd" => "icon-status-dnd",
            _ => "icon-status-offline",
        };
        Sign { icon, size, color }
    };
    platforms.iter().map(sign).collect()
}
