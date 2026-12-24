use fluent_bundle::{FluentArgs, FluentResource, concurrent::FluentBundle};
use serde::{Deserialize, Serialize};
use std::sync::{LazyLock, OnceLock};

const EN: &str = include_str!("../locales/en-US.ftl");
const ZH: &str = include_str!("../locales/zh-CN.ftl");
const RU: &str = include_str!("../locales/ru-RU.ftl");

static ENGLISH: LazyLock<FluentBundle<FluentResource>> = LazyLock::new(|| bundle("en-US", EN));
static CHINESE: LazyLock<FluentBundle<FluentResource>> = LazyLock::new(|| bundle("zh-CN", ZH));
static RUSSIAN: LazyLock<FluentBundle<FluentResource>> = LazyLock::new(|| bundle("ru-RU", RU));
static CLI_LANGUAGE: OnceLock<Language> = OnceLock::new();

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub enum Language {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "en", alias = "en-US")]
    English,
    #[serde(rename = "zh-CN", alias = "zh")]
    Chinese,
    #[serde(rename = "ru", alias = "ru-RU")]
    Russian,
}

impl Language {
    /// Resolve the system preference to a supported language, or English.
    pub fn resolve(self) -> Self {
        if !matches!(self, Self::System) {
            return self;
        }
        let locale = sys_locale::get_locale()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match locale.split(['-', '_', '.', '@']).next() {
            Some("zh") => Self::Chinese,
            Some("ru") => Self::Russian,
            _ => Self::English,
        }
    }

    /// Tell agents which language to use without changing machine-readable outputs.
    pub fn agent_instruction(self) -> String {
        let name = match self.resolve() {
            Self::Chinese => "Simplified Chinese (zh-CN)",
            Self::Russian => "Russian (ru)",
            _ => "English (en)",
        };
        format!(
            "YunPao's selected language is {name}. Write user-facing replies, progress updates, reports, surveys, notes, and free-text JSON fields in {name}, regardless of the language of the task or workflow. Keep JSON keys, fixed schema values (including statuses and classifications), IDs, file paths, commands, code, and verbatim evidence unchanged."
        )
    }

    /// Return the stored language code, including the system option.
    pub fn code(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::English => "en",
            Self::Chinese => "zh-CN",
            Self::Russian => "ru",
        }
    }

    /// Format a message and use the English catalog if its translation is missing.
    pub fn format(self, id: &str, values: &[(&str, &str)]) -> String {
        let bundle = match self.resolve() {
            Self::Chinese => &*CHINESE,
            Self::Russian => &*RUSSIAN,
            _ => &*ENGLISH,
        };
        let mut args = FluentArgs::with_capacity(values.len());
        for &(name, value) in values {
            args.set(name, value);
        }
        let format = |bundle: &FluentBundle<FluentResource>| {
            let pattern = bundle.get_message(id)?.value()?;
            let mut errors = Vec::new();
            let message = bundle.format_pattern(pattern, Some(&args), &mut errors);
            errors.is_empty().then(|| message.into_owned())
        };
        format(bundle)
            .or_else(|| format(&ENGLISH))
            .unwrap_or_else(|| id.to_owned())
    }
}

/// Load a bundled catalog with its own plural and number rules.
fn bundle(lang: &str, source: &str) -> FluentBundle<FluentResource> {
    let mut bundle = FluentBundle::new_concurrent(vec![lang.parse().expect("valid locale ID")]);
    // Keep command examples and filenames verbatim when copied from a terminal.
    bundle.set_use_isolating(false);
    bundle
        .add_resource(FluentResource::try_new(source.to_owned()).expect("valid Fluent catalog"))
        .expect("unique Fluent message IDs");
    bundle
}

/// Select the language for this CLI invocation before parsing arguments.
pub fn set_cli_language(language: Language) {
    let _ = CLI_LANGUAGE.set(language.resolve());
}

/// Translate a message in the CLI language.
pub fn tr(id: &str) -> String {
    tr_with(id, &[])
}

/// Translate a CLI message with named text values such as action names and paths.
pub fn tr_with(id: &str, values: &[(&str, &str)]) -> String {
    CLI_LANGUAGE
        .get_or_init(|| Language::System.resolve())
        .format(id, values)
}
