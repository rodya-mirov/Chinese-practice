//! What stories can be about: lists of people, places and situations, which the user can change.
//! Each story draws one of each.

use std::io;
use std::path::PathBuf;

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::files;
use crate::prompts::{self, Premise};

// All of these can be told in very simple words.
const PEOPLE: &str = include_str!("prompts/people.txt");
const PLACES: &str = include_str!("prompts/places.txt");
const SITUATIONS: &str = include_str!("prompts/situations.txt");

/// The version of the file format that this app writes, and the newest it can read.
/// See `saved/README.md` for how to change it.
const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ideas {
    pub people: Vec<String>,
    pub places: Vec<String>,
    pub situations: Vec<String>,
}

/// The parts of a premise that are given. The others are drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Given {
    pub person: Option<String>,
    pub place: Option<String>,
    pub situation: Option<String>,
}

/// The messages are shown to the user as they are.
#[derive(Debug, thiserror::Error)]
pub enum IdeasError {
    #[error("An idea can’t be blank.")]
    Blank,
    #[error("“{0}” is already in this list.")]
    Repeated(String),
    #[error("Each list needs at least one idea.")]
    Empty,
    #[error("Couldn’t read your story ideas: {0}")]
    Unreadable(io::Error),
    #[error("Couldn’t save your story ideas: {0}")]
    Unsaved(io::Error),
}

impl Ideas {
    /// Those that come with the app. They are only where the user's own lists start.
    pub fn original() -> Self {
        let list = |text: &str| text.lines().map(String::from).collect();
        Self {
            people: list(PEOPLE),
            places: list(PLACES),
            situations: list(SITUATIONS),
        }
    }

    /// Draws one of each. Panics if a list is empty, which those of [`SavedIdeas`] never are.
    pub fn draw(&self) -> Premise {
        self.draw_with(Given::default())
    }

    fn draw_with(&self, given: Given) -> Premise {
        let one = |given: Option<String>, list: &[String]| {
            given.unwrap_or_else(|| list[fastrand::usize(..list.len())].clone())
        };
        Premise {
            person: one(given.person, &self.people),
            place: one(given.place, &self.places),
            situation: one(given.situation, &self.situations),
        }
    }

    /// What the model could be told to write about.
    pub fn example(&self, given: Given) -> String {
        let given = Given {
            person: given.person.as_deref().map(tidy),
            place: given.place.as_deref().map(tidy),
            situation: given.situation.as_deref().map(tidy),
        };
        prompts::premise(&self.draw_with(given))
    }

    fn lists(&mut self) -> [&mut Vec<String>; 3] {
        [&mut self.people, &mut self.places, &mut self.situations]
    }

    fn checked(mut self) -> Result<Self, IdeasError> {
        for list in self.lists() {
            let mut checked: Vec<String> = Vec::new();
            for idea in &*list {
                let idea = tidy(idea);
                if idea.is_empty() {
                    return Err(IdeasError::Blank);
                }
                if checked.contains(&idea) {
                    return Err(IdeasError::Repeated(idea));
                }
                checked.push(idea);
            }
            if checked.is_empty() {
                return Err(IdeasError::Empty);
            }
            *list = checked;
        }
        Ok(self)
    }

    /// Adds the originals that are missing, at the end.
    fn with_originals(mut self) -> Self {
        for (list, original) in self.lists().into_iter().zip(Self::original().lists()) {
            original.retain(|idea| !list.contains(idea));
            list.append(original);
        }
        self
    }
}

/// On one line, without extra spaces.
fn tidy(idea: &str) -> String {
    idea.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Serialize, Deserialize)]
struct Saved {
    format: u32,
    #[serde(flatten)]
    ideas: Ideas,
}

/// The file with the user's ideas.
pub struct SavedIdeas {
    path: PathBuf,
}

impl SavedIdeas {
    /// The file is created when something is first changed. Until then, the ideas are the originals.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn load(&self) -> Result<Ideas, IdeasError> {
        let json = match std::fs::read_to_string(&self.path) {
            Ok(json) => json,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Ideas::original()),
            Err(error) => return Err(IdeasError::Unreadable(error)),
        };
        #[derive(Deserialize)]
        struct Format {
            format: u32,
        }
        let unreadable = |error: serde_json::Error| IdeasError::Unreadable(error.into());
        // On its own, because the rest may look different in a newer format.
        let Format { format } = serde_json::from_str(&json).map_err(unreadable)?;
        if format > FORMAT {
            let error = "they were saved by a newer version of the app";
            return Err(IdeasError::Unreadable(io::Error::other(error)));
        }
        let Saved { ideas, .. } = serde_json::from_str(&json).map_err(unreadable)?;
        // Only a file that was edited by hand can fail this.
        ideas
            .checked()
            .map_err(|error| IdeasError::Unreadable(io::Error::other(error)))
    }

    /// For the next story, which shouldn't fail because of this file.
    pub fn load_or_original(&self) -> Ideas {
        self.load().unwrap_or_else(|error| {
            log::warn!("The story gets one of the original ideas. {error}");
            Ideas::original()
        })
    }

    /// Replaces all of them, and returns them as they were saved. A file that can't be read is left
    /// alone.
    pub fn save(&self, ideas: Ideas) -> Result<Ideas, IdeasError> {
        let ideas = ideas.checked()?;
        self.load()?;
        self.write(ideas)
    }

    /// Adds the originals that are missing.
    pub fn add_originals(&self) -> Result<Ideas, IdeasError> {
        self.write(self.load()?.with_originals())
    }

    /// Puts a file that can't be read aside under another name, so that the ideas are the originals
    /// again. If it can be read after all, nothing changes.
    pub fn start_over(&self) -> Result<Ideas, IdeasError> {
        if let Ok(ideas) = self.load() {
            return Ok(ideas);
        }
        let time = Utc::now().format("%Y-%m-%dT%H-%M-%S-%3fZ");
        let aside = self.path.with_extension(format!("unreadable-{time}.json"));
        std::fs::rename(&self.path, aside).map_err(IdeasError::Unsaved)?;
        self.write(Ideas::original())
    }

    fn write(&self, ideas: Ideas) -> Result<Ideas, IdeasError> {
        let saved = Saved {
            format: FORMAT,
            ideas,
        };
        let json = serde_json::to_string_pretty(&saved).map_err(io::Error::from);
        json.and_then(|json| files::save(&self.path, &(json + "\n")))
            .map_err(IdeasError::Unsaved)?;
        Ok(saved.ideas)
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn saved() -> (TempDir, SavedIdeas) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("not made yet").join("ideas.json");
        (folder, SavedIdeas::new(path))
    }

    fn list(ideas: &[&str]) -> Vec<String> {
        ideas.iter().map(ToString::to_string).collect()
    }

    fn few() -> Ideas {
        Ideas {
            people: list(&["a doctor", "一只猫"]),
            places: list(&["in a taxi"]),
            situations: list(&["someone finds a note", "a small lie gets bigger"]),
        }
    }

    /// The sample is never changed. See `saved/README.md`.
    #[test]
    fn reads_and_writes_the_format() {
        let sample = include_str!("../saved/story-ideas/format-1.json");
        let (_folder, saved) = saved();
        assert_eq!(saved.save(few()).unwrap(), few());
        assert_eq!(std::fs::read_to_string(&saved.path).unwrap(), sample);
        assert_eq!(saved.load().unwrap(), few());
    }

    #[test]
    fn the_originals_can_be_saved_as_they_are() {
        let original = Ideas::original();
        assert_eq!(original.clone().checked().unwrap(), original);
        for idea in original.clone().lists().into_iter().flatten() {
            assert!(!idea.contains(['{', '}']), "{idea}");
        }
        // Nothing is written until something is changed.
        let (_folder, saved) = saved();
        assert_eq!(saved.load().unwrap(), original);
        assert!(!saved.path.exists());
    }

    #[test]
    fn stories_draw_from_the_lists() {
        let ideas = few();
        let drawn: Vec<_> = (0..200).map(|_| ideas.draw()).collect();
        for person in &ideas.people {
            assert!(drawn.iter().any(|premise| premise.person == *person));
        }
        for premise in &drawn {
            assert!(ideas.people.contains(&premise.person));
            assert!(ideas.places.contains(&premise.place));
            assert!(ideas.situations.contains(&premise.situation));
        }
    }

    #[test]
    fn an_example_has_what_it_was_given() {
        let given = Given {
            place: Some(" on  the moon ".into()),
            ..Given::default()
        };
        let example = few().example(given);
        assert!(example.contains(", on the moon."), "{example}");
        assert!(example.contains("a doctor") || example.contains("一只猫"));
    }

    #[test]
    fn ideas_are_tidied_and_mistakes_change_nothing() {
        let (_folder, saved) = saved();
        let with = |people: &[&str]| Ideas {
            people: list(people),
            ..few()
        };
        let tidied = saved.save(with(&["  a tall\n doctor ", "a cat"])).unwrap();
        assert_eq!(tidied, with(&["a tall doctor", "a cat"]));

        for (people, message) in [
            (&["a doctor", " "][..], "blank"),
            (&["a cat", "a dog", "a  cat"], "“a cat” is already"),
            (&[], "at least one"),
        ] {
            let error = saved.save(with(people)).unwrap_err().to_string();
            assert!(error.contains(message), "{error}");
            assert_eq!(saved.load().unwrap(), tidied);
        }
    }

    #[test]
    fn missing_originals_are_added_back_once() {
        let (_folder, saved) = saved();
        saved.save(few()).unwrap();
        let all = saved.add_originals().unwrap();
        assert_eq!(all.people[..2], few().people);
        assert_eq!(all.people.len(), Ideas::original().people.len() + 1);
        for idea in Ideas::original().situations {
            assert!(all.situations.contains(&idea));
        }
        assert_eq!(saved.load().unwrap(), all);
        assert_eq!(saved.add_originals().unwrap(), all);
        // There is no reason to start over.
        assert_eq!(saved.start_over().unwrap(), all);
    }

    #[test]
    fn an_unreadable_file_is_never_overwritten() {
        for json in [
            "{",
            "{}",
            r#"{"format": 2, "packs": []}"#,
            r#"{"format": 1, "people": [], "places": ["b"], "situations": ["c"]}"#,
        ] {
            let (_folder, saved) = saved();
            files::save(&saved.path, json).unwrap();
            assert!(matches!(saved.load(), Err(IdeasError::Unreadable(_))));
            assert!(matches!(saved.save(few()), Err(IdeasError::Unreadable(_))));
            let added = saved.add_originals();
            assert!(matches!(added, Err(IdeasError::Unreadable(_))));
            assert_eq!(std::fs::read_to_string(&saved.path).unwrap(), json);
            assert_eq!(saved.load_or_original(), Ideas::original());

            // Starting over keeps it under another name.
            assert_eq!(saved.start_over().unwrap(), Ideas::original());
            assert_eq!(saved.load().unwrap(), Ideas::original());
            let files = std::fs::read_dir(saved.path.parent().unwrap()).unwrap();
            let texts = files.map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap());
            assert!(texts.into_iter().any(|text| text == json));
        }
    }
}
