//! Shows what people are online from after their names and in their profiles.
//!
//! The client keeps where someone is online from in stores of its own. The same is in
//! the gateway events that fill those, so it is read off them.
mod icons;
mod mobile;
mod page;
mod presence;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{
        badges::{self, Position, ProfileBadge},
        decorations,
        flux::{self, Action},
        user,
    },
    plugins::{Controls, Plugin},
    ui::{TOOLTIPS, ZOOM, kit},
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
    lines: None,
    patches: &[&mobile::PATCH],
    needs: &[
        &badges::PATCH,
        &decorations::PATCH,
        &flux::PATCH,
        &user::CLIENTS,
        &user::PATCH,
        &TOOLTIPS,
        &ZOOM,
    ],
    start: Some(start),
    controls: Some(&Controls {
        ready: decorations::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || {
            SETTINGS.change(|settings| settings.enabled = !settings.enabled);
            decorations::everywhere(shows());
            show_badges();
        },
        settings: Some(|app| kit::open(NAME, app)),
    }),
    page: Some(draw),
};

static BADGE: ProfileBadge = ProfileBadge {
    id: "platform-indicator",
    position: Position::Start,
    should_show: |_| true,
    get_badges: |user| {
        let known = known();
        let platforms = known.of(user.user_id);
        platforms.map(signs).unwrap_or_default()
    },
};

/// Adds the badges to profiles or takes them away, as the settings say.
fn show_badges() {
    if settings::badges() {
        badges::add_profile_badge(&BADGE);
    } else {
        badges::remove_profile_badge(&BADGE);
    }
}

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
        let platforms = id(&author["id"]).and_then(|id| known.of(id));
        platforms.map(signs).unwrap_or_default()
    });
    decorations::everywhere(shows());
    show_badges();
    mobile::add(|person| settings::colors_mobile() && known().on_phone(person));
    Ok(())
}
