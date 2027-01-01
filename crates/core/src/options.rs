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
    /// How hard its words can be. Stories from before there was a choice were asked for with HSK 1
    /// words and short sentences, so the defaults are the closest to them.
    #[serde(default)]
    pub vocabulary: WordLevel,
    #[serde(default)]
    pub grammar: GrammarLevel,
}

impl StoryOptions {
    pub const MOST_REVIEW_WORDS: usize = 10;
}

impl Default for StoryOptions {
    fn default() -> Self {
        Self {
            dialect: Dialect::default(),
            review_words: 5,
            vocabulary: WordLevel::default(),
            grammar: GrammarLevel::default(),
        }
    }
}

/// Everything that is chosen on the new-story screen. The pack isn't one of the [`StoryOptions`],
/// because replies don't depend on it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choices {
    #[serde(flatten)]
    pub story: StoryOptions,
    /// The id of the pack that the story's ideas are drawn from. It may have been deleted since.
    #[serde(default)]
    pub pack: String,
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

/// How hard the words of a story can be. The HSK levels are those of HSK 3.0, and each includes the
/// ones below it. To add one, add it here, and its wording in `prompts.rs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WordLevel {
    #[serde(rename = "extremely-basic")]
    ExtremelyBasic,
    #[serde(rename = "hsk-1")]
    #[default]
    Hsk1,
    #[serde(rename = "hsk-2")]
    Hsk2,
    #[serde(rename = "hsk-3")]
    Hsk3,
    #[serde(rename = "unrestricted")]
    Unrestricted,
}

impl WordLevel {
    /// The easiest first.
    pub const ALL: &[Self] = &[
        Self::ExtremelyBasic,
        Self::Hsk1,
        Self::Hsk2,
        Self::Hsk3,
        Self::Unrestricted,
    ];

    /// The same as in a saved file.
    pub fn id(self) -> &'static str {
        match self {
            Self::ExtremelyBasic => "extremely-basic",
            Self::Hsk1 => "hsk-1",
            Self::Hsk2 => "hsk-2",
            Self::Hsk3 => "hsk-3",
            Self::Unrestricted => "unrestricted",
        }
    }

    /// What the user sees.
    pub fn name(self) -> &'static str {
        match self {
            Self::ExtremelyBasic => "Extremely basic",
            Self::Hsk1 => "HSK 1",
            Self::Hsk2 => "HSK 2",
            Self::Hsk3 => "HSK 3",
            Self::Unrestricted => "No restrictions",
        }
    }

    /// Tells the user what a story will aim for.
    pub fn summary(self) -> &'static str {
        match self {
            Self::ExtremelyBasic => {
                "The commonest everyday words, roughly the easier half of HSK 1, with a few harder ones if the plot needs them."
            }
            Self::Hsk1 => {
                "Words about as hard as the 300 of HSK 1, with a few harder ones if the plot needs them."
            }
            Self::Hsk2 => {
                "Words about as hard as the 500 up to HSK 2, with a few harder ones if the plot needs them."
            }
            Self::Hsk3 => {
                "Words about as hard as the 1,000 up to HSK 3, with a few harder ones if the plot needs them."
            }
            Self::Unrestricted => {
                "Whatever words a native speaker would use, without looking for rare ones."
            }
        }
    }

    pub fn find(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|level| level.id() == id)
    }
}

/// How hard the grammar of a story can be. To add one, add it here, and its wording in `prompts.rs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GrammarLevel {
    #[serde(rename = "beginner")]
    #[default]
    Beginner,
    #[serde(rename = "unrestricted")]
    Unrestricted,
}

impl GrammarLevel {
    /// The easiest first.
    pub const ALL: &[Self] = &[Self::Beginner, Self::Unrestricted];

    /// The same as in a saved file.
    pub fn id(self) -> &'static str {
        match self {
            Self::Beginner => "beginner",
            Self::Unrestricted => "unrestricted",
        }
    }

    /// What the user sees.
    pub fn name(self) -> &'static str {
        match self {
            Self::Beginner => "Beginner",
            Self::Unrestricted => "No restrictions",
        }
    }

    /// Tells the user what a story will aim for.
    pub fn summary(self) -> &'static str {
        match self {
            Self::Beginner => "Short sentences, joined with simple words such as 因为 and 但是.",
            Self::Unrestricted => "Whatever sentences a native speaker would write.",
        }
    }

    pub fn find(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|level| level.id() == id)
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
    pub fn load(&self) -> Choices {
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
        let story = StoryOptions {
            dialect: known(&saved, "dialect").unwrap_or(default.dialect),
            review_words: known(&saved, "review_words")
                .filter(|&count| count <= StoryOptions::MOST_REVIEW_WORDS)
                .unwrap_or(default.review_words),
            vocabulary: known(&saved, "vocabulary").unwrap_or(default.vocabulary),
            grammar: known(&saved, "grammar").unwrap_or(default.grammar),
        };
        Choices {
            story,
            pack: known(&saved, "pack").unwrap_or_default(),
        }
    }

    /// Keeps whatever else is in the file, such as an option from a newer version.
    pub fn save(&self, choices: &Choices) -> io::Result<()> {
        let saved = std::fs::read_to_string(&self.path).ok();
        let mut all: Map<String, Value> = saved
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        if let Value::Object(options) = serde_json::to_value(choices)? {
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
        let options = Choices {
            story: StoryOptions {
                dialect: Dialect::Dongbei,
                review_words: 0,
                vocabulary: WordLevel::Hsk3,
                grammar: GrammarLevel::Unrestricted,
            },
            pack: "travel".into(),
        };
        assert_eq!(SavedOptions::new(&path).load(), Choices::default());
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
            r#"{"vocabulary": "hsk-99", "grammar": 1, "pack": 2}"#,
        ] {
            std::fs::write(&path, json).unwrap();
            assert_eq!(SavedOptions::new(&path).load(), Choices::default());
        }
        // From a newer version, with an option that this one doesn't have.
        std::fs::write(&path, r#"{"length": 9, "dialect": "dongbei"}"#).unwrap();
        assert_eq!(
            SavedOptions::new(&path).load().story.dialect,
            Dialect::Dongbei
        );
    }

    /// The samples are never changed. See `saved/README.md`.
    #[test]
    fn reads_every_format_and_writes_the_newest() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("options.json");
        let saved = SavedOptions::new(&path);
        let mut options = Choices {
            story: StoryOptions {
                dialect: Dialect::Dongbei,
                review_words: 5,
                ..StoryOptions::default()
            },
            pack: String::new(),
        };
        std::fs::write(&path, include_str!("../saved/story-options/1.json")).unwrap();
        assert_eq!(saved.load(), options);

        let second = include_str!("../saved/story-options/2.json");
        options.story.review_words = 3;
        std::fs::write(&path, second).unwrap();
        assert_eq!(saved.load(), options);

        let third = include_str!("../saved/story-options/3.json");
        options.story.vocabulary = WordLevel::Hsk2;
        options.story.grammar = GrammarLevel::Unrestricted;
        std::fs::write(&path, third).unwrap();
        assert_eq!(saved.load(), options);

        let newest = include_str!("../saved/story-options/4.json");
        options.pack = "travel".into();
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
        SavedOptions::new(&path).save(&Choices::default()).unwrap();
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let expected = r#"{"length": 9, "dialect": "standard", "review_words": 5, "vocabulary": "hsk-1", "grammar": "beginner", "pack": ""}"#;
        assert_eq!(saved, serde_json::from_str::<Value>(expected).unwrap());
    }

    #[test]
    fn a_dialect_is_saved_under_its_id() {
        for &dialect in Dialect::ALL {
            assert_eq!(serde_json::to_value(dialect).unwrap(), dialect.id());
            assert_eq!(Dialect::find(dialect.id()), Some(dialect));
        }
    }

    #[test]
    fn a_level_is_saved_under_its_id() {
        for &level in WordLevel::ALL {
            assert_eq!(serde_json::to_value(level).unwrap(), level.id());
            assert_eq!(WordLevel::find(level.id()), Some(level));
        }
        for &level in GrammarLevel::ALL {
            assert_eq!(serde_json::to_value(level).unwrap(), level.id());
            assert_eq!(GrammarLevel::find(level.id()), Some(level));
        }
    }
}
