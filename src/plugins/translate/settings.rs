//! What the plugin is set to, kept in a file only the user can read.
use super::languages::{DEEPL, GOOGLE, KAGI, Languages};
use crate::storage::Kept;
use serde::{Deserialize, Serialize};
use std::sync::MutexGuard;

/// How long a new model's answers may be.
const MAX_TOKENS: u32 = 128_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Service {
    Google,
    Deepl,
    DeeplPro,
    Kagi,
    Ai,
    Mixed,
}

/// A translator that is not an AI model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Builtin {
    Google,
    Deepl,
    DeeplPro,
    Kagi,
}

impl Builtin {
    pub const ALL: [Self; 4] = [Self::Google, Self::Deepl, Self::DeeplPro, Self::Kagi];

    /// What Mixed mode's sources call it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Deepl => "deepl",
            Self::DeeplPro => "deepl-pro",
            Self::Kagi => "kagi",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Google => "Google Translate",
            Self::Deepl => "DeepL Free",
            Self::DeeplPro => "DeepL Pro",
            Self::Kagi => "Kagi",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Openai,
    Anthropic,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    /// The first of a provider's has the provider's own id.
    pub id: String,
    pub model: String,
    pub max_tokens: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    /// The header the key goes in.
    pub header: String,
    pub format: Format,
    pub models: Vec<Model>,
}

/// A provider that is known, by what it is called.
pub struct Preset {
    pub name: &'static str,
    pub base_url: &'static str,
    pub header: &'static str,
    pub format: Format,
    pub model: &'static str,
}

pub const PRESETS: [Preset; 3] = [
    Preset {
        name: "OpenAI",
        base_url: "https://api.openai.com/v1",
        header: "Authorization",
        format: Format::Openai,
        model: "openai/gpt-6-luna",
    },
    Preset {
        name: "OpenRouter",
        base_url: "https://openrouter.ai/api/v1",
        header: "Authorization",
        format: Format::Openai,
        model: "openai/gpt-6-luna",
    },
    Preset {
        name: "Anthropic",
        base_url: "https://api.anthropic.com/v1",
        header: "x-api-key",
        format: Format::Anthropic,
        model: "claude-haiku-5-5",
    },
];

/// The preset whose server `base_url` is on.
pub fn preset(base_url: &str) -> Option<&'static Preset> {
    let host = |url: &str| -> Option<String> {
        let rest = url.strip_prefix("https://")?;
        Some(rest.split('/').next()?.to_lowercase())
    };
    let wanted = host(base_url)?;
    PRESETS
        .iter()
        .find(|preset| host(preset.base_url).as_ref() == Some(&wanted))
}

impl Provider {
    /// One like the preset `name`, or one to fill in.
    pub fn new(name: &str) -> Self {
        let preset = PRESETS.iter().find(|preset| preset.name == name);
        let like = preset.unwrap_or(&PRESETS[0]);
        let id = new_id();
        Self {
            name: name.to_owned(),
            base_url: preset.map_or("", |preset| preset.base_url).to_owned(),
            api_key: String::new(),
            header: like.header.to_owned(),
            format: like.format,
            models: vec![Model {
                id: id.clone(),
                model: like.model.to_owned(),
                max_tokens: MAX_TOKENS,
            }],
            id,
        }
    }
}

impl Model {
    /// One more, to be filled in.
    pub fn new() -> Self {
        Self {
            id: new_id(),
            model: String::new(),
            max_tokens: MAX_TOKENS,
        }
    }
}

/// An id that no other provider or model has.
fn new_id() -> String {
    use std::{
        sync::atomic::{AtomicU32, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |time| time.as_nanos());
    format!("{now:x}-{:x}", COUNT.fetch_add(1, Ordering::Relaxed))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub service: Service,
    /// What messages of others are translated from and to, then the user's own.
    pub received: [String; 2],
    pub sent: [String; 2],
    pub deepl_key: String,
    pub kagi_session: String,
    pub providers: Vec<Provider>,
    /// The id of the model that translates.
    pub selected: String,
    /// The ids of what Mixed mode asks, and of the model that judges.
    pub sources: Vec<String>,
    pub judge: String,
    /// What translates when the judge fails.
    pub fallback: Builtin,
    /// Whether the user's own messages are translated as they are sent.
    pub automatic: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let provider = Provider::new(PRESETS[0].name);
        Self {
            enabled: false,
            service: Service::Google,
            received: ["auto".into(), "en".into()],
            sent: ["auto".into(), "en".into()],
            deepl_key: String::new(),
            kagi_session: String::new(),
            selected: provider.id.clone(),
            sources: vec!["google".into(), provider.id.clone()],
            judge: provider.id.clone(),
            providers: vec![provider],
            fallback: Builtin::Google,
            automatic: false,
        }
    }
}

impl Settings {
    pub fn languages(&self) -> Languages {
        match self.service {
            Service::Google | Service::Ai | Service::Mixed => GOOGLE,
            Service::Deepl | Service::DeeplPro => DEEPL,
            Service::Kagi => KAGI,
        }
    }

    /// Changes the translator, and the languages to ones that it has.
    pub fn choose(&mut self, service: Service) {
        let before = self.languages();
        self.service = service;
        let after = self.languages();
        if std::ptr::eq(before, after) {
            return;
        }
        let from = after[0].0;
        let to = if std::ptr::eq(after, GOOGLE) {
            "en"
        } else if std::ptr::eq(after, DEEPL) {
            "en-us"
        } else {
            "en_us"
        };
        self.received = [from.into(), to.into()];
        self.sent = [from.into(), to.into()];
    }

    /// Every model there is, with its provider.
    pub fn models(&self) -> impl Iterator<Item = (&Provider, &Model)> {
        let of = |provider| -> _ { Provider::models_of(provider) };
        self.providers.iter().flat_map(of)
    }

    /// The model `id`, else the first there is.
    pub fn model(&self, id: &str) -> Option<(&Provider, &Model)> {
        self.models()
            .find(|(_, model)| model.id == id)
            .or_else(|| self.models().next())
    }

    /// Lets go of whatever names a model that is gone.
    pub fn forget_removed(&mut self) {
        let known = self
            .models()
            .map(|(_, model)| model.id.clone())
            .collect::<Vec<_>>();
        let first = known.first().cloned().unwrap_or_default();
        self.sources.retain(|source| {
            known.contains(source) || Builtin::ALL.iter().any(|builtin| builtin.id() == source)
        });
        for chosen in [&mut self.selected, &mut self.judge] {
            if !known.contains(chosen) {
                chosen.clone_from(&first);
            }
        }
    }
}

impl Provider {
    fn models_of(&self) -> impl Iterator<Item = (&Self, &Model)> {
        self.models.iter().map(move |model| (self, model))
    }
}

static SETTINGS: Kept<Settings> = Kept::new("translate");

pub fn settings() -> MutexGuard<'static, Settings> {
    SETTINGS.get()
}

/// Changes the settings and saves them.
pub fn change(change: impl FnOnce(&mut Settings)) {
    SETTINGS.change(change);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_as_they_were_saved() {
        let mut settings = Settings::default();
        settings.providers.push(Provider::new("Anthropic"));
        settings.choose(Service::DeeplPro);
        let text = serde_json::to_string(&settings).unwrap();
        assert!(text.contains("\"deepl-pro\"") && text.contains("\"anthropic\""));
        let back = serde_json::from_str::<Settings>(&text).unwrap();
        assert_eq!(back.providers, settings.providers);
        assert_eq!(back.sent, ["", "en-us"]);
        assert!(!serde_json::from_str::<Settings>("{}").unwrap().enabled);
    }

    #[test]
    fn languages_follow_the_translator() {
        let mut settings = Settings {
            received: ["auto".into(), "fr".into()],
            ..Settings::default()
        };
        settings.choose(Service::Mixed);
        assert_eq!(settings.received[1], "fr");
        for service in [Service::Kagi, Service::Deepl, Service::Google] {
            settings.choose(service);
            for code in settings.received.iter().chain(&settings.sent) {
                assert!(
                    crate::plugins::translate::languages::name(settings.languages(), code)
                        .is_some(),
                    "{code}"
                );
            }
        }
    }

    #[test]
    fn removed_models_are_forgotten() {
        let mut settings = Settings::default();
        settings.providers.push(Provider::new("OpenRouter"));
        let left = settings.providers[1].id.clone();
        settings.providers.remove(0);
        settings.forget_removed();
        assert_eq!(settings.sources, ["google"]);
        assert_eq!([&settings.selected, &settings.judge], [&left; 2]);
    }

    #[test]
    fn presets_are_known_by_their_server() {
        let name = |url| preset(url).map(|preset| preset.name);
        assert_eq!(name("https://API.anthropic.com/v1/"), Some("Anthropic"));
        assert_eq!(name("https://api.anthropic.com.evil.com/v1"), None);
        assert_eq!(name("http://api.openai.com/v1"), None);
    }
}
