//! The plugin's settings page.
use super::settings::SETTINGS;
use crate::ui::kit::Page;

pub(super) fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    page.toggle(
        "domain",
        "Domain",
        "Remove the untrusted domain popup when opening links. Sites Discord knows to be \
         dangerous, and links that open other apps, still ask.",
        now.domain,
        |_| SETTINGS.change(|settings| settings.domain = !settings.domain),
    );
    page.toggle(
        "file",
        "File",
        "Remove the 'Potentially Dangerous Download' popup when opening links",
        now.file,
        |_| SETTINGS.change(|settings| settings.file = !settings.file),
    );
}
