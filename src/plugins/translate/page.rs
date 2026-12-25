//! The plugin's settings, in the order of Vencord's and on Discord's own elements.
use super::{
    ai,
    languages::Languages,
    service::{self, DEEPL_KEY, KAGI_SESSION, Refusal, rejected},
    settings::{
        Builtin, Format, Model, PRESETS, Provider, Service, Settings, change, preset, settings,
    },
};
use crate::ui::kit::{Choice, Page};
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// How checking a key went.
#[derive(Clone)]
enum Check {
    Running,
    Works,
    Failed(String),
}

static CHECKS: Mutex<Option<HashMap<String, Check>>> = Mutex::new(None);

fn checks() -> MutexGuard<'static, Option<HashMap<String, Check>>> {
    CHECKS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Has `ask` tell, on a thread of its own, whether the credential `id` works.
fn check(id: &str, ask: impl FnOnce() -> Result<(), String> + Send + 'static) {
    let note = |id: &str, check| {
        checks()
            .get_or_insert_default()
            .insert(id.to_owned(), check)
    };
    note(id, Check::Running);
    let id = id.to_owned();
    std::thread::spawn(move || {
        let end = match ask() {
            Ok(()) => Check::Works,
            Err(error) => Check::Failed(error),
        };
        checks().get_or_insert_default().insert(id, end);
    });
}

fn unchecked(id: &str) {
    if let Some(checks) = checks().as_mut() {
        checks.remove(id);
    }
    service::note_credential(id, false);
}

const SERVICES: [(&str, &str, Service); 6] = [
    ("google", "Google Translate", Service::Google),
    ("deepl", "DeepL Free - API key required", Service::Deepl),
    (
        "deepl-pro",
        "DeepL Pro - API key required",
        Service::DeeplPro,
    ),
    ("kagi", "Kagi Translate - API key required", Service::Kagi),
    ("ai", "AI - API key required", Service::Ai),
    ("mixed", "Mixed - AI API key required", Service::Mixed),
];

pub fn draw(page: &mut Page) {
    // Its own copy, as what the page does changes the settings.
    let now = settings().clone();
    let chosen = SERVICES
        .iter()
        .find(|(.., service)| *service == now.service);
    page.select(
        "service",
        "Translation provider",
        "The text of a message goes to the provider you choose.",
        &SERVICES.map(|(id, label, _)| (id, label)),
        chosen.map_or("", |(id, ..)| id),
        |id, _| {
            if let Some((.., service)) = SERVICES.iter().find(|(known, ..)| *known == id) {
                change(|settings| settings.choose(*service));
            }
        },
    );
    match now.service {
        Service::Google => {}
        Service::Deepl | Service::DeeplPro => deepl(page, &now),
        Service::Kagi => kagi(page, &now),
        Service::Ai => {
            models(
                page,
                &now,
                "model",
                "Model",
                &now.selected,
                |settings, id| {
                    settings.selected = id;
                },
            );
        }
        Service::Mixed => mixed(page, &now),
    }
    page.toggle(
        "automatic",
        "Auto Translate",
        "Automatically translate your messages before sending. You can also click the translate \
         button in the chat bar to toggle this.",
        now.automatic,
        |_| change(|settings| settings.automatic = !settings.automatic),
    );
    page.divider();
    let list = now.languages();
    language(
        page,
        list,
        "received-from",
        "Language incoming messages are translated from",
        &now.received[0],
        |settings, code| settings.received[0] = code,
    );
    language(
        page,
        list,
        "received-to",
        "Language incoming messages are translated to",
        &now.received[1],
        |settings, code| settings.received[1] = code,
    );
    language(
        page,
        list,
        "sent-from",
        "Language your messages are translated from",
        &now.sent[0],
        |settings, code| settings.sent[0] = code,
    );
    language(
        page,
        list,
        "sent-to",
        "Language your messages are translated to",
        &now.sent[1],
        |settings, code| settings.sent[1] = code,
    );
    if matches!(now.service, Service::Ai | Service::Mixed) {
        providers(page, &now);
    }
}

/// What stands for a code that is empty, which a dropdown takes for nothing chosen.
const DETECT: &str = "detect";

fn language(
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

/// A dropdown of every model there is.
fn models(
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

fn label(provider: &Provider, model: &Model) -> String {
    format!("{} / {}", provider.name, model.model)
}

fn mixed(page: &mut Page, now: &Settings) {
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

/// A field for a key, how the key is doing, and a button that checks it. A key that
/// is kept never shows again.
fn credential(
    page: &mut Page,
    id: &str,
    title: &str,
    key: &str,
    save: impl FnOnce(&str),
    test: impl Fn() -> Result<(), String> + Clone + Send + 'static,
) {
    let state = checks().as_ref().and_then(|checks| checks.get(id).cloned());
    let about = match &state {
        Some(Check::Running) => "Checking…",
        Some(Check::Works) => "API key works.",
        Some(Check::Failed(error)) => error,
        None if rejected(id) => "It was turned down last time and may have expired.",
        None if key.trim().is_empty() => "Not set.",
        None => "Saved. Type a new one to replace it.",
    };
    page.field(&format!("key-{id}"), title, about, "", |typed| {
        unchecked(id);
        save(typed);
    });
    if matches!(state, Some(Check::Running)) {
        page.changing();
    } else if !key.trim().is_empty() {
        let (id, name) = (id.to_owned(), format!("check-{id}"));
        page.buttons(vec![Choice::new(
            &name,
            "Check API key",
            false,
            move |_| {
                check(&id, test.clone());
            },
        )]);
    }
}

fn deepl(page: &mut Page, now: &Settings) {
    credential(
        page,
        DEEPL_KEY,
        "DeepL API key",
        &now.deepl_key,
        |key| change(|settings| settings.deepl_key = key.to_owned()),
        || {
            let settings = settings().clone();
            // The keys of the free plan end in this.
            let pro = !settings.deepl_key.trim().ends_with(":fx");
            let result = service::deepl(&settings, pro, "Hello.", "en", "fr");
            result.map(|_| ()).map_err(Refusal::explain)
        },
    );
}

fn kagi(page: &mut Page, now: &Settings) {
    credential(
        page,
        KAGI_SESSION,
        "Kagi session",
        &now.kagi_session,
        |token| change(|settings| settings.kagi_session = token.to_owned()),
        || {
            let settings = settings().clone();
            service::kagi(&settings, "Hello.", "en_us", "fr").map(|_| ())
        },
    );
}

fn providers(page: &mut Page, now: &Settings) {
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
fn change_provider(id: &str, edit: impl FnOnce(&mut Provider)) {
    change(|settings| {
        if let Some(provider) = settings.providers.iter_mut().find(|known| known.id == id) {
            edit(provider);
        }
    });
}

/// A provider's settings.
fn edit(page: &mut Page, provider: &Provider) {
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
fn server(url: &str) -> Option<&str> {
    url.strip_prefix("https://")?.split('/').next()
}

/// The model at `at` of the provider `id`.
fn model(page: &mut Page, id: &str, at: usize, model: &Model) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_stays_with_its_server() {
        assert_eq!(server("https://a.com/v1"), server("https://a.com/v2"));
        assert_ne!(server("https://a.com/v1"), server("https://b.com/v1"));
        assert_ne!(server("https://a.com"), server("https://a.co"));
    }
}
