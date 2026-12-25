//! The models and custom servers.
use super::keys::{credential, deepl, kagi};
use crate::{
    plugins::translate::{
        ai,
        settings::{Builtin, Format, Model, PRESETS, Provider, Settings, change, preset, settings},
    },
    ui::kit::{Choice, Page},
};

/// A dropdown of every model there is.
pub(super) fn models(
    page: &mut Page,
    now: &Settings,
    name: &str,
    title: &str,
    chosen: &str,
    choose: fn(&mut Settings, String),
) {
    let options = now
        .models()
        .map(|(provider, model)| (model.id.clone(), label(provider, model)))
        .collect::<Vec<_>>();
    let about = if options.is_empty() {
        "Add a provider below."
    } else {
        ""
    };
    let chosen = now.model(chosen).map_or("", |(_, model)| &model.id);
    page.select(name, title, about, &options, chosen, move |id, _| {
        change(|settings| choose(settings, id.to_owned()));
    });
}

pub(super) fn label(provider: &Provider, model: &Model) -> String {
    format!("{} / {}", provider.name, model.model)
}

pub(super) fn mixed(page: &mut Page, now: &Settings) {
    page.heading("Translation sources");
    page.line(
        "Choose at least two sources. Each is asked, then the judge picks the best translation.",
    );
    let builtins =
        Builtin::ALL.map(|builtin| (builtin.id().to_owned(), builtin.label().to_owned()));
    let of_ai = now
        .models()
        .map(|(provider, model)| (model.id.clone(), label(provider, model)));
    for (id, label) in builtins.into_iter().chain(of_ai) {
        let on = now.sources.contains(&id);
        page.toggle(&format!("source-{id}"), &label, "", on, move |_| {
            change(|settings| {
                let count = settings.sources.len();
                settings.sources.retain(|source| *source != id);
                if settings.sources.len() == count {
                    settings.sources.push(id.clone());
                }
            });
        });
    }
    models(
        page,
        now,
        "judge",
        "Judge model",
        &now.judge,
        |settings, id| {
            settings.judge = id;
        },
    );
    page.select(
        "fallback",
        "Judge fallback",
        "Translates when the judge fails.",
        &Builtin::ALL.map(|builtin| (builtin.id(), builtin.label())),
        now.fallback.id(),
        |id, _| {
            if let Some(builtin) = Builtin::ALL.into_iter().find(|known| known.id() == id) {
                change(|settings| settings.fallback = builtin);
            }
        },
    );
    deepl(page, now);
    kagi(page, now);
}

pub(super) fn providers(page: &mut Page, now: &Settings) {
    for provider in &now.providers {
        page.divider();
        edit(page, provider);
    }
    page.divider();
    let names = PRESETS.iter().map(|preset| preset.name).chain(["Custom"]);
    let names = names.map(|name| (name, name)).collect::<Vec<_>>();
    page.select("add", "Add provider", "", &names, "", |name, _| {
        change(|settings| {
            settings.providers.push(Provider::new(name));
            settings.forget_removed();
        });
    });
}

/// Changes the provider `id`, if it is still there.
pub(super) fn change_provider(id: &str, edit: impl FnOnce(&mut Provider)) {
    change(|settings| {
        if let Some(provider) = settings.providers.iter_mut().find(|known| known.id == id) {
            edit(provider);
        }
    });
}

/// A provider's settings.
pub(super) fn edit(page: &mut Page, provider: &Provider) {
    let id = &provider.id;
    page.field(
        &format!("name-{id}"),
        "Provider name",
        "",
        &provider.name,
        |text| {
            if !text.is_empty() {
                change_provider(id, |provider| provider.name = text.to_owned());
            }
        },
    );
    let tested = id.clone();
    credential(
        page,
        id,
        "API key",
        &provider.api_key,
        |key| change_provider(id, |provider| provider.api_key = key.to_owned()),
        move || {
            let known = settings()
                .providers
                .iter()
                .find(|known| known.id == tested)
                .cloned();
            ai::check(&known.ok_or("The provider was removed.")?)
        },
    );
    let about = if ai::valid_url(&provider.base_url) {
        "Include the API version path. Changing the server removes the key."
    } else {
        "Enter an HTTPS base URL without credentials or a fragment."
    };
    page.field(
        &format!("url-{id}"),
        "Base URL",
        about,
        &provider.base_url,
        |text| {
            change_provider(id, |provider| {
                // The key is for the old server.
                if server(text) != server(&provider.base_url) {
                    provider.api_key.clear();
                }
                provider.base_url = text.to_owned();
            });
        },
    );
    if preset(&provider.base_url).is_none() {
        let about = "Authorization adds the Bearer prefix.";
        page.field(
            &format!("header-{id}"),
            "Auth header",
            about,
            &provider.header,
            |text| {
                change_provider(id, |provider| provider.header = text.to_owned());
            },
        );
        let owner = id.clone();
        let chosen = match provider.format {
            Format::Openai => "OpenAI",
            Format::Anthropic => "Anthropic",
        };
        let formats = [("OpenAI", "OpenAI"), ("Anthropic", "Anthropic")];
        let about = "Match your endpoint's API.";
        page.select(
            &format!("format-{id}"),
            "API format",
            about,
            &formats,
            chosen,
            move |name, _| {
                let format = if name == "Anthropic" {
                    Format::Anthropic
                } else {
                    Format::Openai
                };
                change_provider(&owner, |provider| provider.format = format);
            },
        );
    }
    for (at, model) in provider.models.iter().enumerate() {
        self::model(page, id, at, model);
    }
    let (more, gone) = (id.clone(), id.clone());
    page.buttons(vec![
        Choice::new(&format!("more-{id}"), "Add model", false, move |_| {
            change_provider(&more, |provider| provider.models.push(Model::new()));
        }),
        Choice::new(
            &format!("remove-{id}"),
            "Remove provider",
            false,
            move |_| {
                change(|settings| {
                    settings.providers.retain(|provider| provider.id != gone);
                    settings.forget_removed();
                });
            },
        ),
    ]);
}

/// The part of `url` that says which server it is on.
pub(super) fn server(url: &str) -> Option<&str> {
    url.strip_prefix("https://")?.split('/').next()
}

/// The model at `at` of the provider `id`.
pub(super) fn model(page: &mut Page, id: &str, at: usize, model: &Model) {
    let with = |edit: &dyn Fn(&mut Model)| {
        change_provider(id, |provider| {
            if let Some(model) = provider.models.get_mut(at) {
                edit(model);
            }
        });
    };
    let about = "The provider's model ID.";
    page.field(
        &format!("model-{}", model.id),
        "Model",
        about,
        &model.model,
        |text| {
            with(&|model| model.model = text.to_owned());
        },
    );
    let tokens = model.max_tokens.to_string();
    let about = "Response length limit, a positive whole number.";
    page.field(
        &format!("tokens-{}", model.id),
        "Max tokens",
        about,
        &tokens,
        |text| {
            if let Some(tokens) = text.parse().ok().filter(|&tokens| tokens > 0) {
                with(&|model| model.max_tokens = tokens);
            }
        },
    );
    if at > 0 {
        let (owner, own) = (id.to_owned(), model.id.clone());
        let name = format!("drop-{own}");
        page.buttons(vec![Choice::new(&name, "Remove model", false, move |_| {
            change_provider(&owner, |provider| {
                provider.models.retain(|model| model.id != own);
            });
            change(Settings::forget_removed);
        })]);
    }
}
