//! Shows what people are online from after their names and in their profiles.
//!
//! The client keeps where someone is online from in stores of its own. The same is in
//! the gateway events that fill those, so it is read off them.
mod icons;
mod page;
mod presence;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{
        badges, decorations,
        flux::{self, Action},
        mobile,
    },
    plugins::{Controls, Plugin},
    ui::kit,
};
use icons::signs;
use page::draw;
use presence::{hear, id, known};
use settings::{SETTINGS, shows};

const NAME: &str = "PlatformIndicators";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Adds platform indicators (Desktop, Mobile, Web...) to users",
    required: false,
    start: Some(start),
    controls: Some(&Controls {
        ready: decorations::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || {
            SETTINGS.change(|settings| settings.enabled = !settings.enabled);
            decorations::everywhere(shows());
        },
        settings: Some(|_| kit::open(NAME)),
    }),
    page: Some(draw),
};

fn start() -> Result<(), String> {
    crate::api::install()?;
    flux::intercept(|event| {
        hear(event);
        Action::Pass
    });
    decorations::add(|message| {
        let author = &message.json["author"];
        if !shows() || author["bot"] == true {
            return Vec::new();
        }
        let known = known();
        let platforms = id(&author["id"]).and_then(|id| known.platforms.get(&id));
        platforms.map(signs).unwrap_or_default()
    });
    decorations::everywhere(shows());
    badges::add(|person| {
        if !settings::badges() {
            return Vec::new();
        }
        known()
            .platforms
            .get(&person)
            .map(signs)
            .unwrap_or_default()
    });
    mobile::add(|person| settings::colors_mobile() && known().on_phone(person));
    Ok(())
}
