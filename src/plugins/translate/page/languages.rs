//! Choosing languages.
use crate::{
    plugins::translate::{
        languages::Languages,
        settings::{Settings, change},
    },
    ui::kit::Page,
};

/// What stands for a code that is empty, which a dropdown takes for nothing chosen.
pub(super) const DETECT: &str = "detect";

pub(super) fn language(
    page: &mut Page,
    list: Languages,
    name: &str,
    title: &str,
    chosen: &str,
    set: fn(&mut Settings, String),
) {
    let shown = |code: &'static str| if code.is_empty() { DETECT } else { code };
    // Only what is translated from can be detected.
    let from = name.ends_with("from");
    let options = list.iter().skip(usize::from(!from));
    let options = options
        .map(|&(code, label)| (shown(code), label))
        .collect::<Vec<_>>();
    let chosen = if chosen.is_empty() { DETECT } else { chosen };
    // Each translator has languages of its own, so each has its own dropdown.
    let id = format!("{name}-{}", list.len());
    page.select(&id, title, "", &options, chosen, move |code, _| {
        let code = if code == DETECT { "" } else { code };
        change(|settings| set(settings, code.to_owned()));
    });
}
