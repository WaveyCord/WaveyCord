//! The plugin's settings page, with the overrides.
use super::{
    overrides::{ANY, Override},
    settings::SETTINGS,
};
use crate::ui::kit::{Choice, Page};

const METHODS: [(&str, &str); 6] = [
    (ANY, "Any method"),
    ("GET", "GET"),
    ("POST", "POST"),
    ("PUT", "PUT"),
    ("PATCH", "PATCH"),
    ("DELETE", "DELETE"),
];

pub(super) fn draw(page: &mut Page) {
    let overrides = SETTINGS.get().overrides.clone();
    page.heading("Overrides");
    page.line("Requests to these addresses get your answer, and never reach Discord.");
    for rule in &overrides {
        page.divider();
        one(page, rule);
    }
    page.divider();
    page.buttons(vec![Choice::new("add", "Add Override", true, |_| {
        SETTINGS.change(|settings| {
            let id = settings.overrides.iter().map(|rule| rule.id).max();
            settings.overrides.push(Override {
                id: id.unwrap_or(0) + 1,
                ..Override::default()
            });
        });
    })]);
}

fn one(page: &mut Page, rule: &Override) {
    let id = rule.id;
    let name = |of: &str| format!("{of}-{id}");
    page.toggle(
        &name("on"),
        if rule.address.is_empty() {
            "New override"
        } else {
            &rule.address
        },
        "",
        rule.enabled,
        move |_| change(id, |rule| rule.enabled = !rule.enabled),
    );
    page.field(
        &name("address"),
        "Address",
        "Part of it, or all of it with * for anything, as in discord.com/api/v9/channels/*/messages*",
        &rule.address,
        |typed| change(id, |rule| typed.clone_into(&mut rule.address)),
    );
    page.select(
        &name("method"),
        "Method",
        "",
        &METHODS,
        &rule.method,
        move |method, _| change(id, |rule| method.clone_into(&mut rule.method)),
    );
    page.field(
        &name("status"),
        "Status",
        "From 200 to 599",
        &rule.status.to_string(),
        |typed| {
            let status = typed.parse().ok();
            if let Some(status) = status.filter(|status| (200..600).contains(status)) {
                change(id, |rule| rule.status = status);
            }
        },
    );
    page.field(
        &name("body"),
        "Response",
        "What Discord gets, such as JSON",
        &rule.body,
        |typed| change(id, |rule| typed.clone_into(&mut rule.body)),
    );
    page.buttons(vec![Choice::new(
        &name("remove"),
        "Remove",
        false,
        move |_| SETTINGS.change(|settings| settings.overrides.retain(|rule| rule.id != id)),
    )]);
}

fn change(id: u64, change: impl FnOnce(&mut Override)) {
    SETTINGS.change(|settings| {
        if let Some(rule) = settings.overrides.iter_mut().find(|rule| rule.id == id) {
            change(rule);
        }
    });
}
