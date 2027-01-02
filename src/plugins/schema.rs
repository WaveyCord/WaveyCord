//! Declarative settings UI schema backed by [`crate::storage::Kept`].
//!
//! Plugins whose settings page is a list of toggles, text fields, or dropdowns can
//! describe their UI as a static slice of [`Setting<T>`] instead of hand-writing
//! repetitive `Page` builder closures.
use crate::{api::App, storage::Kept, ui::kit::Page};
use serde::{Serialize, de::DeserializeOwned};

/// One declarative control on a plugin's settings page.
pub enum Setting<T: 'static> {
    Toggle {
        id: &'static str,
        title: &'static str,
        about: &'static str,
        get: fn(&T) -> bool,
        set: fn(&mut T, bool),
        after: Option<fn(&App)>,
    },
    Text {
        id: &'static str,
        title: &'static str,
        about: &'static str,
        get: fn(&T) -> String,
        set: fn(&mut T, String),
    },
    Select {
        id: &'static str,
        title: &'static str,
        about: &'static str,
        options: &'static [(&'static str, &'static str)],
        get: fn(&T) -> String,
        set: fn(&mut T, &str),
        after: Option<fn(&App)>,
    },
}

/// Renders `items` onto `page`, reading from and persisting changes into `store`.
pub fn draw<T>(page: &mut Page, store: &'static Kept<T>, items: &[Setting<T>])
where
    T: Clone + Default + Serialize + DeserializeOwned + 'static,
{
    let current = store.get().clone();
    for item in items {
        match *item {
            Setting::Toggle {
                id,
                title,
                about,
                get,
                set,
                after,
            } => {
                let value = get(&current);
                page.toggle(id, title, about, value, move |app| {
                    store.change(|settings| {
                        let next = !get(settings);
                        set(settings, next);
                    });
                    if let Some(after) = after {
                        after(app);
                    }
                });
            }
            Setting::Text {
                id,
                title,
                about,
                get,
                set,
            } => {
                let value = get(&current);
                page.field(id, title, about, &value, |typed| {
                    if typed != value {
                        store.change(|settings| set(settings, typed.to_owned()));
                    }
                });
            }
            Setting::Select {
                id,
                title,
                about,
                options,
                get,
                set,
                after,
            } => {
                let chosen = get(&current);
                page.select(id, title, about, options, &chosen, move |picked, app| {
                    store.change(|settings| set(settings, picked));
                    if let Some(after) = after {
                        after(app);
                    }
                });
            }
        }
    }
}
