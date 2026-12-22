use crate::i18n::Language;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

pub const HOTKEYS: [&str; 3] = ["Control+Alt+R", "Control+Alt+D", "Control+Shift+Space"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Sonnet,
    Opus,
    Haiku,
}

impl Model {
    pub const ALL: [Model; 3] = [Model::Sonnet, Model::Opus, Model::Haiku];

    pub fn key(self) -> &'static str {
        match self {
            Model::Sonnet => "sonnet",
            Model::Opus => "opus",
            Model::Haiku => "haiku",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Model::Sonnet => "Sonnet: better writing",
            Model::Opus => "Opus: most capable, slower",
            Model::Haiku => "Haiku: faster",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }
}

/// The popup shows the quick buttons in one row.
pub const MAX_QUICK: usize = 4;

/// What the user changed for one action. Empty means the default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Custom {
    pub prompt: String,
    pub quick: Vec<String>,
}

/// The JSON keys of each action's `Custom`, in `ActionId` order.
const CUSTOM_KEYS: [(&str, &str); 3] =
    [("draftPrompt", "draftQuick"), ("explainPrompt", "explainQuick"), ("translatePrompt", "translateQuick")];

/// One quick button per entry, without blanks and no more than fit.
pub fn clean_quick<'a>(entries: impl Iterator<Item = &'a str>) -> Vec<String> {
    entries.map(str::trim).filter(|e| !e.is_empty()).take(MAX_QUICK).map(str::to_string).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub hotkey: String,
    pub draft_model: Model,
    pub explain_model: Model,
    pub translate_model: Model,
    pub language: Language,
    pub cli_path: String,
    pub primary_language: String,
    pub secondary_language: String,
    pub auto_bar: bool,
    /// Shows Add to vocabulary on the icon bar.
    pub vocab_enabled: bool,
    /// Where Add to vocabulary sends entries.
    pub inbox_url: String,
    /// Indexed by `ActionId`.
    pub custom: [Custom; 3],
}

pub fn default_cli_path(windows: bool, home: &str) -> String {
    if windows {
        format!("{}\\.local\\bin\\claude.exe", home.trim_end_matches('\\'))
    } else {
        format!("{}/.local/bin/claude", home.trim_end_matches('/'))
    }
}

pub fn defaults() -> Settings {
    let home = dirs::home_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    Settings {
        hotkey: HOTKEYS[0].to_string(),
        draft_model: Model::Sonnet,
        explain_model: Model::Sonnet,
        translate_model: Model::Sonnet,
        language: Language::English,
        cli_path: default_cli_path(cfg!(windows), &home),
        primary_language: "Vietnamese".into(),
        secondary_language: "English".into(),
        auto_bar: true,
        vocab_enabled: false,
        inbox_url: String::new(),
        custom: Default::default(),
    }
}

fn non_empty(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(str::to_string)
}

/// Keeps each valid value and uses the default for anything else.
pub fn parse_settings(raw: &Value, defaults: &Settings) -> Settings {
    let empty = Map::new();
    let input = raw.as_object().unwrap_or(&empty);
    let get = |key: &str| input.get(key);
    let model = |key: &str| get(key).and_then(Value::as_str).and_then(Model::from_key);
    // Older versions saved one "model", used by Draft reply and Translate.
    let shared = model("model");
    let inbox_url = get("inboxUrl")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|url| is_inbox_url(url))
        .map_or_else(|| defaults.inbox_url.clone(), str::to_string);
    Settings {
        hotkey: get("hotkey")
            .and_then(Value::as_str)
            .filter(|h| HOTKEYS.contains(h))
            .map_or_else(|| defaults.hotkey.clone(), str::to_string),
        draft_model: model("draftModel").or(shared).unwrap_or(defaults.draft_model),
        explain_model: model("explainModel").unwrap_or(defaults.explain_model),
        translate_model: model("translateModel").or(shared).unwrap_or(defaults.translate_model),
        language: get("language").and_then(Value::as_str).and_then(Language::from_key).unwrap_or(defaults.language),
        cli_path: non_empty(get("cliPath")).unwrap_or_else(|| defaults.cli_path.clone()),
        primary_language: non_empty(get("primaryLanguage")).unwrap_or_else(|| defaults.primary_language.clone()),
        secondary_language: non_empty(get("secondaryLanguage")).unwrap_or_else(|| defaults.secondary_language.clone()),
        auto_bar: get("autoBar").and_then(Value::as_bool).unwrap_or(defaults.auto_bar),
        // Versions that had no checkbox showed the action as soon as an inbox URL was set.
        vocab_enabled: get("vocabEnabled").and_then(Value::as_bool).unwrap_or(!inbox_url.is_empty()),
        inbox_url,
        custom: CUSTOM_KEYS.map(|(prompt, quick)| Custom {
            prompt: non_empty(get(prompt)).unwrap_or_default(),
            quick: get(quick)
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |list| clean_quick(list.iter().filter_map(Value::as_str))),
        }),
    }
}

/// An empty value is allowed, anything else must be an http(s) address.
pub fn is_inbox_url(url: &str) -> bool {
    url.is_empty() || url.starts_with("https://") || url.starts_with("http://")
}

pub fn load_settings(path: &Path, defaults: &Settings) -> Settings {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .map_or_else(|| defaults.clone(), |raw| parse_settings(&raw, defaults))
}

/// Writes a temporary file and renames it, so a crash never leaves half a file.
pub fn save_settings(path: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut value = json!({
        "hotkey": settings.hotkey,
        "draftModel": settings.draft_model.key(),
        "explainModel": settings.explain_model.key(),
        "translateModel": settings.translate_model.key(),
        "language": settings.language.key(),
        "cliPath": settings.cli_path,
        "primaryLanguage": settings.primary_language,
        "secondaryLanguage": settings.secondary_language,
        "autoBar": settings.auto_bar,
        "vocabEnabled": settings.vocab_enabled,
        "inboxUrl": settings.inbox_url,
    });
    for ((prompt, quick), custom) in CUSTOM_KEYS.into_iter().zip(&settings.custom) {
        value[prompt] = json!(custom.prompt);
        value[quick] = json!(custom.quick);
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_string_pretty(&value)?)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> Settings {
        Settings {
            hotkey: "Control+Alt+R".into(),
            draft_model: Model::Sonnet,
            explain_model: Model::Sonnet,
            translate_model: Model::Sonnet,
            language: Language::English,
            cli_path: "/default/claude".into(),
            primary_language: "Vietnamese".into(),
            secondary_language: "English".into(),
            auto_bar: true,
            vocab_enabled: false,
            inbox_url: String::new(),
            custom: Default::default(),
        }
    }

    #[test]
    fn keeps_and_saves_the_vocabulary_settings() {
        let url = "https://abc.mockapi.io/api/v1/inbox";
        let parsed = parse_settings(&json!({ "inboxUrl": format!(" {url} "), "vocabEnabled": false }), &defaults());
        assert_eq!((parsed.inbox_url.as_str(), parsed.vocab_enabled), (url, false));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        save_settings(&path, &Settings { inbox_url: url.into(), vocab_enabled: true, ..defaults() }).unwrap();
        let loaded = load_settings(&path, &defaults());
        assert_eq!((loaded.inbox_url.as_str(), loaded.vocab_enabled), (url, true));
    }

    #[test]
    fn shows_vocabulary_for_an_inbox_url_saved_before_the_checkbox() {
        let url = "https://abc.mockapi.io/api/v1/inbox";
        assert!(parse_settings(&json!({ "inboxUrl": url }), &defaults()).vocab_enabled);
        assert!(!parse_settings(&json!({}), &defaults()).vocab_enabled);
    }

    #[test]
    fn ignores_an_inbox_url_that_is_not_http() {
        assert_eq!(parse_settings(&json!({ "inboxUrl": "ftp://x" }), &defaults()).inbox_url, "");
        assert_eq!(parse_settings(&json!({ "inboxUrl": 3 }), &defaults()).inbox_url, "");
    }

    #[test]
    fn offers_the_hotkeys_from_the_spec() {
        assert_eq!(HOTKEYS, ["Control+Alt+R", "Control+Alt+D", "Control+Shift+Space"]);
    }

    #[test]
    fn keeps_valid_values() {
        let parsed = parse_settings(
            &json!({
                "draftModel": "haiku",
                "explainModel": "haiku",
                "translateModel": "haiku",
                "autoBar": false,
                "language": "vi",
                "primaryLanguage": "Japanese",
                "hotkey": "Control+Alt+D"
            }),
            &defaults(),
        );
        assert_eq!(parsed.draft_model, Model::Haiku);
        assert_eq!(parsed.explain_model, Model::Haiku);
        assert_eq!(parsed.translate_model, Model::Haiku);
        assert!(!parsed.auto_bar);
        assert_eq!(parsed.language, Language::Vietnamese);
        assert_eq!(parsed.primary_language, "Japanese");
        assert_eq!(parsed.hotkey, "Control+Alt+D");
    }

    #[test]
    fn keeps_opus_for_every_action() {
        let parsed = parse_settings(
            &json!({ "draftModel": "opus", "explainModel": "opus", "translateModel": "opus" }),
            &defaults(),
        );
        assert_eq!(parsed.draft_model.key(), "opus");
        assert_eq!(parsed.explain_model.key(), "opus");
        assert_eq!(parsed.translate_model.key(), "opus");
    }

    #[test]
    fn saves_and_loads_custom_prompts_and_quick_buttons() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut saved = defaults();
        saved.custom[1] = Custom { prompt: "Explain like I am five.".into(), quick: vec!["Shorter".into()] };
        save_settings(&path, &saved).unwrap();
        assert_eq!(load_settings(&path, &defaults()), saved);
        let raw: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(raw["explainPrompt"], "Explain like I am five.");
        assert_eq!(raw["explainQuick"], json!(["Shorter"]));
    }

    #[test]
    fn cleans_hand_edited_quick_buttons() {
        let parsed = parse_settings(
            &json!({ "draftQuick": [" One ", "", 5, "Two", "Three", "Four", "Five"], "draftPrompt": "  " }),
            &defaults(),
        );
        assert_eq!(parsed.custom[0].quick, ["One", "Two", "Three", "Four"]);
        assert_eq!(parsed.custom[0].prompt, "");
    }

    #[test]
    fn falls_back_to_defaults_for_invalid_values() {
        for raw in [
            json!({ "hotkey": "Control+Q" }),
            json!({ "language": "fr" }),
            json!({ "language": 1 }),
            json!({ "model": "gpt" }),
            json!({ "draftModel": "gpt" }),
            json!({ "explainModel": 5 }),
            json!({ "translateModel": "" }),
            json!({ "cliPath": 5 }),
            json!({ "cliPath": "  " }),
            json!({ "primaryLanguage": "" }),
            json!({ "secondaryLanguage": null }),
            json!({ "autoBar": "yes" }),
            json!(null),
            json!("text"),
            json!([]),
        ] {
            assert_eq!(parse_settings(&raw, &defaults()), defaults(), "{raw}");
        }
    }

    #[test]
    fn moves_the_old_shared_model_to_draft_and_translate() {
        let parsed = parse_settings(&json!({ "model": "haiku" }), &defaults());
        assert_eq!(parsed.draft_model, Model::Haiku);
        assert_eq!(parsed.translate_model, Model::Haiku);
        // The old setting never applied to Explain.
        assert_eq!(parsed.explain_model, Model::Sonnet);
        let parsed = parse_settings(&json!({ "model": "haiku", "draftModel": "sonnet" }), &defaults());
        assert_eq!(parsed.draft_model, Model::Sonnet);
        assert_eq!(parsed.translate_model, Model::Haiku);
    }

    #[test]
    fn returns_defaults_for_a_missing_or_corrupt_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(load_settings(&path, &defaults()), defaults());
        fs::write(&path, "{not json").unwrap();
        assert_eq!(load_settings(&path, &defaults()), defaults());
    }

    #[test]
    fn saves_and_loads_with_the_electron_key_names() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("settings.json");
        let saved = Settings {
            draft_model: Model::Haiku,
            explain_model: Model::Haiku,
            translate_model: Model::Haiku,
            language: Language::Vietnamese,
            ..defaults()
        };
        save_settings(&path, &saved).unwrap();
        assert_eq!(load_settings(&path, &defaults()), saved);
        let raw: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(raw["draftModel"], "haiku");
        assert_eq!(raw["explainModel"], "haiku");
        assert_eq!(raw["translateModel"], "haiku");
        assert_eq!(raw["language"], "vi");
        assert_eq!(raw["cliPath"], "/default/claude");
    }

    #[test]
    fn uses_the_native_cli_location_on_each_platform() {
        assert_eq!(default_cli_path(false, "/Users/a"), "/Users/a/.local/bin/claude");
        assert_eq!(default_cli_path(true, "C:\\Users\\a"), "C:\\Users\\a\\.local\\bin\\claude.exe");
    }
}
