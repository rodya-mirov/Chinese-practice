//! What the user can choose about a new story.

use std::io;
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::files;

/// Kept with each chat too, so that its replies follow the same instructions as its story.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryOptions {
    #[serde(default)]
    pub dialect: Dialect,
    /// How many words to practise the story should have. None in chats from before there were any.
    #[serde(default)]
    pub review_words: usize,
}

impl StoryOptions {
    pub const MOST_REVIEW_WORDS: usize = 10;
}

impl Default for StoryOptions {
    fn default() -> Self {
        Self {
            dialect: Dialect::default(),
            review_words: 5,
        }
    }
}

/// To add one, add it here, and its wording in `prompts.rs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dialect {
    #[default]
    Standard,
    Dongbei,
}

impl Dialect {
    /// In the order they are offered.
    pub const ALL: &[Self] = &[Self::Standard, Self::Dongbei];

    /// The same as in a saved file.
    pub fn id(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Dongbei => "dongbei",
        }
    }

    /// What the user sees.
    pub fn name(self) -> &'static str {
        match self {
            Self::Standard => "Standard Mandarin",
            Self::Dongbei => "东北话",
        }
    }

    pub fn find(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|dialect| dialect.id() == id)
    }
}

/// The file that remembers what was chosen last.
pub struct SavedOptions {
    path: PathBuf,
}

impl SavedOptions {
    /// The file is created when something is first saved.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Whatever can't be read or isn't known has its default. The rest is kept.
    pub fn load(&self) -> StoryOptions {
        let saved = match std::fs::read_to_string(&self.path) {
            Ok(json) => serde_json::from_str(&json).map_err(io::Error::from),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Value::Null),
            Err(error) => Err(error),
        };
        let saved = saved.unwrap_or_else(|error| {
            log::warn!("Couldn’t read the saved story options: {error}");
            Value::Null
        });
        let default = StoryOptions::default();
        StoryOptions {
            dialect: known(&saved, "dialect").unwrap_or(default.dialect),
            review_words: known(&saved, "review_words")
                .filter(|&count| count <= StoryOptions::MOST_REVIEW_WORDS)
                .unwrap_or(default.review_words),
        }
    }

    /// Keeps whatever else is in the file, such as an option from a newer version.
    pub fn save(&self, options: &StoryOptions) -> io::Result<()> {
        let saved = std::fs::read_to_string(&self.path).ok();
        let mut all: Map<String, Value> = saved
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        if let Value::Object(options) = serde_json::to_value(options)? {
            all.extend(options);
        }
        let mut json = serde_json::to_string_pretty(&all)?;
        json.push('\n');
        files::save(&self.path, &json)
    }
}

fn known<T: DeserializeOwned>(saved: &Value, name: &str) -> Option<T> {
    let value = saved.get(name).cloned();
    value.and_then(|value| serde_json::from_value(value).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_remembered() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("not made yet").join("options.json");
        let options = StoryOptions {
            dialect: Dialect::Dongbei,
            review_words: 0,
        };
        assert_eq!(SavedOptions::new(&path).load(), StoryOptions::default());
        SavedOptions::new(&path).save(&options).unwrap();
        assert_eq!(SavedOptions::new(&path).load(), options);
    }

    #[test]
    fn what_cannot_be_read_has_its_default() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("options.json");
        for json in [
            "",
            "{",
            "[]",
            "{}",
            r#"{"dialect": "martian", "review_words": 11}"#,
            r#"{"review_words": -1}"#,
        ] {
            std::fs::write(&path, json).unwrap();
            assert_eq!(SavedOptions::new(&path).load(), StoryOptions::default());
        }
        // From a newer version, with an option that this one doesn't have.
        std::fs::write(&path, r#"{"length": 9, "dialect": "dongbei"}"#).unwrap();
        assert_eq!(SavedOptions::new(&path).load().dialect, Dialect::Dongbei);
    }

    /// The samples are never changed. See `saved/README.md`.
    #[test]
    fn reads_every_format_and_writes_the_newest() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("options.json");
        let saved = SavedOptions::new(&path);
        let mut options = StoryOptions {
            dialect: Dialect::Dongbei,
            review_words: 5,
        };
        std::fs::write(&path, include_str!("../saved/story-options/1.json")).unwrap();
        assert_eq!(saved.load(), options);

        let newest = include_str!("../saved/story-options/2.json");
        options.review_words = 3;
        std::fs::write(&path, newest).unwrap();
        assert_eq!(saved.load(), options);
        std::fs::remove_file(&path).unwrap();
        saved.save(&options).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), newest);
    }

    #[test]
    fn options_it_does_not_know_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("options.json");
        std::fs::write(&path, r#"{"length": 9, "dialect": "dongbei"}"#).unwrap();
        SavedOptions::new(&path)
            .save(&StoryOptions::default())
            .unwrap();
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let expected = r#"{"length": 9, "dialect": "standard", "review_words": 5}"#;
        assert_eq!(saved, serde_json::from_str::<Value>(expected).unwrap());
    }

    #[test]
    fn a_dialect_is_saved_under_its_id() {
        for &dialect in Dialect::ALL {
            assert_eq!(serde_json::to_value(dialect).unwrap(), dialect.id());
            assert_eq!(Dialect::find(dialect.id()), Some(dialect));
        }
    }
}
