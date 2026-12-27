//! The models the user can choose from.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Model {
    /// OpenRouter's name for it.
    pub id: &'static str,
    /// What the user sees.
    pub name: &'static str,
}

impl Model {
    /// In the order they are offered. To add a model, add it here.
    ///
    /// It has to support structured output and low reasoning effort. To try each one, run the
    /// `models` example.
    pub const ALL: &[Self] = &[
        Self::new("anthropic/claude-haiku-5.5", "Claude Haiku 5.5"),
        Self::new("anthropic/claude-sonnet-5.6", "Claude Sonnet 5.6"),
        Self::new("anthropic/claude-opus-5.6", "Claude Opus 5.6"),
        Self::new("openai/gpt-6.2-sol", "GPT-6.2 Sol"),
        Self::new("google/gemini-3.8-flash", "Gemini 3.8 Flash"),
        Self::new("qwen/qwen4-max", "Qwen4-Max"),
    ];

    /// The one in use whenever the app starts.
    pub const DEFAULT: Self = Self::ALL[1];

    /// Two that aren't the default, so that a test notices when the default is used instead of the
    /// model that was chosen.
    #[cfg(test)]
    pub(crate) const OTHERS: [Self; 2] = [Self::ALL[0], Self::ALL[2]];

    const fn new(id: &'static str, name: &'static str) -> Self {
        Self { id, name }
    }

    pub(crate) fn find(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|model| model.id == id)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_default_is_sonnet() {
        assert_eq!(Model::DEFAULT.id, "anthropic/claude-sonnet-5.6");
    }

    #[test]
    fn the_others_are_not_the_default() {
        assert!(!Model::OTHERS.contains(&Model::DEFAULT));
        assert_ne!(Model::OTHERS[0], Model::OTHERS[1]);
    }

    #[test]
    fn ids_and_names_are_unique() {
        let ids: HashSet<_> = Model::ALL.iter().map(|model| model.id).collect();
        let names: HashSet<_> = Model::ALL.iter().map(|model| model.name).collect();
        assert_eq!(ids.len(), Model::ALL.len());
        assert_eq!(names.len(), Model::ALL.len());
    }
}
