use crate::settings::{Model, Settings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionId {
    Draft,
    Explain,
    Translate,
}

pub struct ActionInfo {
    pub title: &'static str,
    pub editable: bool,
    pub input_label: &'static str,
    /// One-click rewrite instructions shown as chips above the input.
    pub quick: &'static [&'static str],
}

impl ActionId {
    pub fn info(self) -> ActionInfo {
        match self {
            ActionId::Draft => ActionInfo {
                title: "Draft reply",
                editable: true,
                input_label: "Or say how to rewrite it…",
                quick: &["Shorter", "Friendlier", "More formal", "Decline politely"],
            },
            ActionId::Explain => ActionInfo {
                title: "Explain",
                editable: false,
                input_label: "Ask a follow-up question…",
                quick: &["Simpler", "Give an example", "Shorter"],
            },
            ActionId::Translate => ActionInfo {
                title: "Translate",
                editable: false,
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
        [ActionId::Draft, ActionId::Explain, ActionId::Translate].into_iter().find(|a| a.key() == key)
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

    #[test]
    fn only_draft_is_editable() {
        assert!(ActionId::Draft.info().editable);
        assert!(!ActionId::Explain.info().editable);
        assert!(!ActionId::Translate.info().editable);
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
}
