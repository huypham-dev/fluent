use crate::prompt::default_task;
use crate::settings::{Model, Settings, clean_quick};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionId {
    Draft,
    Explain,
    Translate,
}

pub struct ActionInfo {
    pub title: &'static str,
    /// Enter on an empty input copies the result and closes the popup.
    pub enter_copies: bool,
    pub input_label: &'static str,
    /// One-click rewrite instructions shown as chips above the input.
    pub quick: &'static [&'static str],
}

impl ActionId {
    /// In the order of `Settings::custom` and the Settings tabs.
    pub const ALL: [ActionId; 3] = [ActionId::Draft, ActionId::Explain, ActionId::Translate];

    pub fn info(self) -> ActionInfo {
        match self {
            ActionId::Draft => ActionInfo {
                title: "Draft reply",
                enter_copies: true,
                input_label: "Or say how to rewrite it…",
                quick: &["Shorter", "Friendlier", "More formal", "Decline politely"],
            },
            ActionId::Explain => ActionInfo {
                title: "Explain",
                enter_copies: false,
                input_label: "Ask a follow-up question…",
                quick: &["Simpler", "Give an example", "Shorter"],
            },
            ActionId::Translate => ActionInfo {
                title: "Translate",
                enter_copies: false,
                input_label: "Or say how to rewrite it…",
                quick: &["More casual", "More formal", "Shorter", "Friendlier"],
            },
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ActionId::Draft => "draft",
            ActionId::Explain => "explain",
            ActionId::Translate => "translate",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.key() == key)
    }

    /// The task part of the system prompt: the user's, or the default.
    pub fn task(self, settings: &Settings) -> String {
        let custom = &settings.custom[self as usize].prompt;
        if custom.is_empty() { default_task(self).to_string() } else { custom.clone() }
    }

    /// The quick buttons: the user's, or the default ones.
    pub fn quick(self, settings: &Settings) -> Vec<String> {
        let custom = &settings.custom[self as usize].quick;
        if custom.is_empty() { self.default_quick() } else { custom.clone() }
    }

    fn default_quick(self) -> Vec<String> {
        self.info().quick.iter().map(|q| (*q).to_string()).collect()
    }

    /// What to save for the text in the prompt box. Nothing for the default, so that a later
    /// version can improve it for users who never changed it.
    pub fn custom_prompt(self, text: &str) -> String {
        let text = text.trim();
        if text == default_task(self) { String::new() } else { text.to_string() }
    }

    /// What to save for the quick buttons box, which has one button per line.
    pub fn custom_quick(self, text: &str) -> Vec<String> {
        let quick = clean_quick(text.lines());
        if quick == self.default_quick() { Vec::new() } else { quick }
    }

    /// The model the user chose for this action, for the first result and its follow-ups.
    pub fn model(self, settings: &Settings) -> Model {
        match self {
            ActionId::Draft => settings.draft_model,
            ActionId::Explain => settings.explain_model,
            ActionId::Translate => settings.translate_model,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Custom;

    #[test]
    fn only_draft_copies_with_enter() {
        assert!(ActionId::Draft.info().enter_copies);
        assert!(!ActionId::Explain.info().enter_copies);
        assert!(!ActionId::Translate.info().enter_copies);
    }

    #[test]
    fn uses_the_model_chosen_for_each_action() {
        let settings = Settings {
            draft_model: Model::Haiku,
            explain_model: Model::Sonnet,
            translate_model: Model::Haiku,
            ..crate::settings::defaults()
        };
        assert_eq!(ActionId::Draft.model(&settings), Model::Haiku);
        assert_eq!(ActionId::Explain.model(&settings), Model::Sonnet);
        assert_eq!(ActionId::Translate.model(&settings), Model::Haiku);
    }

    #[test]
    fn round_trips_keys() {
        assert_eq!(ActionId::from_key("translate"), Some(ActionId::Translate));
        assert_eq!(ActionId::from_key("other"), None);
    }

    #[test]
    fn uses_the_default_prompt_and_buttons_until_the_user_changes_them() {
        let mut settings = crate::settings::defaults();
        assert_eq!(ActionId::Explain.task(&settings), default_task(ActionId::Explain));
        assert_eq!(ActionId::Explain.quick(&settings), ["Simpler", "Give an example", "Shorter"]);
        settings.custom[1] = Custom { prompt: "Be brief.".into(), quick: vec!["Why?".into()] };
        assert_eq!(ActionId::Explain.task(&settings), "Be brief.");
        assert_eq!(ActionId::Explain.quick(&settings), ["Why?"]);
        assert_eq!(ActionId::Draft.task(&settings), default_task(ActionId::Draft));
    }

    #[test]
    fn stores_nothing_for_unchanged_or_empty_text() {
        // So a later version can improve the default for users who never changed it.
        let action = ActionId::Explain;
        assert_eq!(action.custom_prompt(default_task(action)), "");
        assert_eq!(action.custom_prompt("  \n"), "");
        assert_eq!(action.custom_prompt(" Be brief. \n"), "Be brief.");
        assert!(action.custom_quick("Simpler\nGive an example\nShorter\n").is_empty());
        assert!(action.custom_quick("\n \n").is_empty());
        assert_eq!(action.custom_quick("Why?\n\n How? \n3\n4\n5"), ["Why?", "How?", "3", "4"]);
    }
}
