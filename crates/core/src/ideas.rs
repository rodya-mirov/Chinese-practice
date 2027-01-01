//! What stories can be about: packs of people, places and situations, which the user can change.
//! Each story draws one of each from one pack.

use std::io;
use std::path::PathBuf;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::files;
use crate::prompts::{self, Premise};

/// A pack that comes with the app. Its id never changes, because it is in the user's files.
struct Original {
    id: &'static str,
    name: &'static str,
    people: &'static str,
    places: &'static str,
    situations: &'static str,
}

macro_rules! original {
    ($id:literal, $name:literal) => {
        Original {
            id: $id,
            name: $name,
            people: include_str!(concat!("prompts/ideas/", $id, "/people.txt")),
            places: include_str!(concat!("prompts/ideas/", $id, "/places.txt")),
            situations: include_str!(concat!("prompts/ideas/", $id, "/situations.txt")),
        }
    };
}

// All of these can be told in very simple words.
const ORIGINALS: [Original; 4] = [
    original!("default", "Default"),
    original!("travel", "Travel"),
    original!("restaurant", "Restaurant"),
    original!("domestic-life", "Domestic Life"),
];

/// The version of the file format that this app writes, and the newest it can read.
///
/// 2 sorted the ideas into packs. Before, there was one set of lists, which is the default pack now.
///
/// See `saved/README.md` for how to change it.
const FORMAT: u32 = 2;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ideas {
    pub people: Vec<String>,
    pub places: Vec<String>,
    pub situations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    pub id: String,
    pub name: String,
    #[serde(flatten)]
    pub ideas: Ideas,
}

/// At least one of them can be used for stories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Packs(pub Vec<Pack>);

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
    #[error("A pack needs a name.")]
    Nameless,
    #[error("There already is a pack called “{0}”.")]
    SameName(String),
    #[error("Stories need at least one pack with an idea in each list.")]
    NoPack,
    #[error("There is no such pack.")]
    UnknownPack,
    #[error("Couldn’t read your story ideas: {0}")]
    Unreadable(io::Error),
    #[error("Couldn’t save your story ideas: {0}")]
    Unsaved(io::Error),
}

impl Ideas {
    fn lists(&self) -> [&Vec<String>; 3] {
        [&self.people, &self.places, &self.situations]
    }

    fn lists_mut(&mut self) -> [&mut Vec<String>; 3] {
        [&mut self.people, &mut self.places, &mut self.situations]
    }

    fn check(&mut self) -> Result<(), IdeasError> {
        for list in self.lists_mut() {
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
            *list = checked;
        }
        Ok(())
    }
}

impl Pack {
    fn original(original: &Original) -> Self {
        let list = |text: &str| text.lines().map(String::from).collect();
        Self {
            id: original.id.into(),
            name: original.name.into(),
            ideas: Ideas {
                people: list(original.people),
                places: list(original.places),
                situations: list(original.situations),
            },
        }
    }

    /// Whether stories can use it. A new pack is empty at first.
    pub fn usable(&self) -> bool {
        self.ideas.lists().iter().all(|list| !list.is_empty())
    }

    /// Draws one of each that isn't given. None if there is nothing to draw from.
    fn draw(&self, given: Given) -> Option<Premise> {
        let one = |given: Option<String>, list: &[String]| {
            given.or_else(|| fastrand::choice(list).cloned())
        };
        Some(Premise {
            person: one(given.person, &self.ideas.people)?,
            place: one(given.place, &self.ideas.places)?,
            situation: one(given.situation, &self.ideas.situations)?,
            pack: Some(self.name.clone()),
        })
    }
}

impl Packs {
    /// Those that come with the app. They are only where the user's own start.
    pub fn original() -> Self {
        Self(ORIGINALS.iter().map(Pack::original).collect())
    }

    /// The pack with this id, or the first one if stories can't use that.
    pub fn usable(&self, id: &str) -> Option<&Pack> {
        let usable = || self.0.iter().filter(|pack| pack.usable());
        usable()
            .find(|pack| pack.id == id)
            .or_else(|| usable().next())
    }

    /// Draws one of each from the pack that [`Self::usable`] finds.
    pub fn draw(&self, id: &str) -> Premise {
        let drawn = self.usable(id).and_then(|pack| pack.draw(Given::default()));
        drawn.unwrap_or_else(Premise::original)
    }

    /// What the model could be told to write about. None if the pack doesn't have enough ideas.
    pub fn example(&self, id: &str, given: Given) -> Option<String> {
        let given = Given {
            person: given.person.as_deref().map(tidy),
            place: given.place.as_deref().map(tidy),
            situation: given.situation.as_deref().map(tidy),
        };
        let pack = self.0.iter().find(|pack| pack.id == id)?;
        pack.draw(given).map(|premise| prompts::premise(&premise))
    }

    fn checked(mut self) -> Result<Self, IdeasError> {
        let mut names: Vec<String> = Vec::new();
        for pack in &mut self.0 {
            pack.name = tidy(&pack.name);
            if pack.name.is_empty() {
                return Err(IdeasError::Nameless);
            }
            if names.contains(&pack.name) {
                return Err(IdeasError::SameName(pack.name.clone()));
            }
            names.push(pack.name.clone());
            pack.ideas.check()?;
        }
        if !self.0.iter().any(Pack::usable) {
            return Err(IdeasError::NoPack);
        }
        Ok(self)
    }
}

impl Premise {
    /// Drawn from the default pack as it comes with the app.
    pub fn original() -> Self {
        let pack = Pack::original(&ORIGINALS[0]);
        pack.draw(Given::default())
            .expect("the default pack has ideas")
    }
}

/// On one line, without extra spaces.
fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Serialize, Deserialize)]
struct Saved {
    format: u32,
    packs: Packs,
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

    pub fn load(&self) -> Result<Packs, IdeasError> {
        let json = match std::fs::read_to_string(&self.path) {
            Ok(json) => json,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Packs::original()),
            Err(error) => return Err(IdeasError::Unreadable(error)),
        };
        #[derive(Deserialize)]
        struct Format {
            format: u32,
        }
        let unreadable = |error: serde_json::Error| IdeasError::Unreadable(error.into());
        // On its own, because the rest looks different in each format.
        let Format { format } = serde_json::from_str(&json).map_err(unreadable)?;
        let packs = match format {
            1 => {
                // Everything that was saved is in the default pack. The other packs are new.
                let mut packs = Packs::original();
                packs.0[0].ideas = serde_json::from_str(&json).map_err(unreadable)?;
                packs
            }
            FORMAT => {
                let saved: Saved = serde_json::from_str(&json).map_err(unreadable)?;
                saved.packs
            }
            _ => {
                let error = "they were saved by a newer version of the app";
                return Err(IdeasError::Unreadable(io::Error::other(error)));
            }
        };
        // Only a file that was edited by hand can fail this.
        packs
            .checked()
            .map_err(|error| IdeasError::Unreadable(io::Error::other(error)))
    }

    /// For the next story, which shouldn't fail because of this file.
    pub fn load_or_original(&self) -> Packs {
        self.load().unwrap_or_else(|error| {
            log::warn!("Stories get the original ideas. {error}");
            Packs::original()
        })
    }

    /// Replaces all of them, and returns them as they were saved. A list that had ideas has to keep
    /// one. A file that can't be read is left alone.
    pub fn save(&self, packs: Packs) -> Result<Packs, IdeasError> {
        let packs = packs.checked()?;
        for old in self.load()?.0 {
            let Some(new) = packs.0.iter().find(|pack| pack.id == old.id) else {
                continue;
            };
            let lists = old.ideas.lists().into_iter().zip(new.ideas.lists());
            for (old, new) in lists {
                if new.is_empty() && !old.is_empty() {
                    return Err(IdeasError::Empty);
                }
            }
        }
        self.write(packs)
    }

    /// Adds an empty pack at the end.
    pub fn create_pack(&self, name: String) -> Result<Packs, IdeasError> {
        let mut packs = self.load()?;
        packs.0.push(Pack {
            id: Uuid::new_v4().to_string(),
            name,
            ideas: Ideas::default(),
        });
        self.write(packs.checked()?)
    }

    /// Adds the originals that are missing from a pack that came with the app, or all of the pack.
    pub fn add_originals(&self, id: &str) -> Result<Packs, IdeasError> {
        let original = ORIGINALS.iter().find(|original| original.id == id);
        let mut original = Pack::original(original.ok_or(IdeasError::UnknownPack)?);
        let mut packs = self.load()?;
        match packs.0.iter_mut().find(|pack| pack.id == id) {
            Some(pack) => {
                let lists = pack.ideas.lists_mut().into_iter();
                for (list, original) in lists.zip(original.ideas.lists_mut()) {
                    original.retain(|idea| !list.contains(idea));
                    list.append(original);
                }
            }
            None => packs.0.push(original),
        }
        // Another pack can have been given its name.
        self.write(packs.checked()?)
    }

    /// Puts a file that can't be read aside under another name, so that the ideas are the originals
    /// again. If it can be read after all, nothing changes.
    pub fn start_over(&self) -> Result<Packs, IdeasError> {
        if let Ok(packs) = self.load() {
            return Ok(packs);
        }
        let time = Utc::now().format("%Y-%m-%dT%H-%M-%S-%3fZ");
        let aside = self.path.with_extension(format!("unreadable-{time}.json"));
        std::fs::rename(&self.path, aside).map_err(IdeasError::Unsaved)?;
        self.write(Packs::original())
    }

    fn write(&self, packs: Packs) -> Result<Packs, IdeasError> {
        let saved = Saved {
            format: FORMAT,
            packs,
        };
        let json = serde_json::to_string_pretty(&saved).map_err(io::Error::from);
        json.and_then(|json| files::save(&self.path, &(json + "\n")))
            .map_err(IdeasError::Unsaved)?;
        Ok(saved.packs)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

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

    const MARRIAGE: &str = "00000000-0000-4000-8000-000000000001";

    /// A pack that stories can use, and one that isn't finished.
    fn two() -> Packs {
        let pack = |id: &str, name: &str, ideas| Pack {
            id: id.into(),
            name: name.into(),
            ideas,
        };
        let started = Ideas {
            people: list(&["a bride"]),
            ..Ideas::default()
        };
        Packs(vec![
            pack("default", "Mine", few()),
            pack(MARRIAGE, "Marriage", started),
        ])
    }

    // The samples are never changed. See `saved/README.md`.
    const FIRST: &str = include_str!("../saved/story-ideas/format-1.json");
    const SECOND: &str = include_str!("../saved/story-ideas/format-2.json");

    #[test]
    fn reads_the_first_format_as_the_default_pack() {
        let (_folder, saved) = saved();
        files::save(&saved.path, FIRST).unwrap();
        let packs = saved.load().unwrap();
        let mut expected = Packs::original();
        expected.0[0].ideas = few();
        assert_eq!(packs, expected);
        assert_eq!(std::fs::read_to_string(&saved.path).unwrap(), FIRST);

        // Any change saves it in the newest format, with nothing lost.
        saved.save(packs).unwrap();
        assert_ne!(std::fs::read_to_string(&saved.path).unwrap(), FIRST);
        assert_eq!(saved.load().unwrap(), expected);
    }

    #[test]
    fn reads_and_writes_the_newest_format() {
        let (_folder, saved) = saved();
        assert_eq!(saved.save(two()).unwrap(), two());
        assert_eq!(std::fs::read_to_string(&saved.path).unwrap(), SECOND);
        assert_eq!(saved.load().unwrap(), two());
    }

    #[test]
    fn the_originals_can_be_saved_as_they_are() {
        let original = Packs::original();
        assert_eq!(original.clone().checked().unwrap(), original);
        let names: Vec<_> = original.0.iter().map(|pack| pack.name.as_str()).collect();
        assert_eq!(names, ["Default", "Travel", "Restaurant", "Domestic Life"]);
        for pack in &original.0 {
            assert!(pack.usable(), "{}", pack.name);
            for idea in pack.ideas.lists().into_iter().flatten() {
                assert!(!idea.contains(['{', '}']), "{idea}");
                assert!(!idea.ends_with('.'), "{idea}");
            }
        }
        // Nothing is written until something is changed.
        let (_folder, saved) = saved();
        assert_eq!(saved.load().unwrap(), original);
        assert!(!saved.path.exists());
    }

    #[test]
    fn stories_draw_only_from_the_chosen_pack() {
        let packs = Packs::original();
        for pack in &packs.0 {
            let drawn: Vec<_> = (0..300).map(|_| packs.draw(&pack.id)).collect();
            let people: HashSet<_> = drawn.iter().map(|premise| &premise.person).collect();
            assert!(people.len() > 1);
            for premise in &drawn {
                assert_eq!(premise.pack.as_ref(), Some(&pack.name));
                assert!(pack.ideas.people.contains(&premise.person));
                assert!(pack.ideas.places.contains(&premise.place));
                assert!(pack.ideas.situations.contains(&premise.situation));
            }
        }
    }

    #[test]
    fn a_pack_that_cannot_be_used_is_replaced_by_the_first_that_can() {
        for id in [MARRIAGE, "deleted"] {
            assert_eq!(two().usable(id).unwrap().id, "default");
            assert_eq!(two().draw(id).pack.unwrap(), "Mine");
        }
        let mut packs = two();
        packs.0.reverse();
        assert_eq!(packs.usable(MARRIAGE).unwrap().id, "default");
    }

    #[test]
    fn an_example_has_what_it_was_given() {
        let given = Given {
            place: Some(" on  the moon ".into()),
            ..Given::default()
        };
        let example = two().example("default", given.clone()).unwrap();
        assert!(example.contains(", on the moon."), "{example}");
        assert!(example.contains("a doctor") || example.contains("一只猫"));
        // It has no situations yet.
        assert_eq!(two().example(MARRIAGE, given), None);
    }

    #[test]
    fn mistakes_change_nothing() {
        let (_folder, saved) = saved();
        let with = |people: &[&str]| {
            let mut packs = two();
            packs.0[0].ideas.people = list(people);
            packs
        };
        let tidied = saved.save(with(&["  a tall\n doctor ", "a cat"])).unwrap();
        assert_eq!(tidied, with(&["a tall doctor", "a cat"]));

        let named = |name: &str| {
            let mut packs = two();
            packs.0[1].name = name.into();
            packs
        };
        let mut unfinished = two();
        unfinished.0.remove(0);
        for (packs, message) in [
            (with(&["a doctor", " "]), "blank"),
            (with(&["a cat", "a dog", "a  cat"]), "“a cat” is already"),
            (with(&[]), "at least one"),
            (named(" "), "needs a name"),
            (named(" Mine"), "called “Mine”"),
            (unfinished, "at least one pack"),
            (Packs(Vec::new()), "at least one pack"),
        ] {
            let error = saved.save(packs).unwrap_err().to_string();
            assert!(error.contains(message), "{error}");
            assert_eq!(saved.load().unwrap(), tidied);
        }
    }

    #[test]
    fn a_list_that_had_ideas_keeps_one() {
        let (_folder, saved) = saved();
        saved.save(two()).unwrap();
        let mut packs = two();
        packs.0[1].ideas.people.clear();
        assert!(matches!(saved.save(packs), Err(IdeasError::Empty)));
        // The whole pack can go, though.
        let mut packs = two();
        packs.0.pop();
        assert_eq!(saved.save(packs.clone()).unwrap(), packs);
    }

    #[test]
    fn a_new_pack_is_empty() {
        let (_folder, saved) = saved();
        saved.save(two()).unwrap();
        let packs = saved.create_pack("  Work ".into()).unwrap();
        let new = packs.0.last().unwrap();
        assert_eq!((new.name.as_str(), &new.ideas), ("Work", &Ideas::default()));
        assert!(!new.usable());
        assert_eq!(packs.0[..2], two().0);
        assert_eq!(saved.load().unwrap(), packs);
        let again = saved.create_pack("Work".into());
        assert!(matches!(again, Err(IdeasError::SameName(_))));
    }

    #[test]
    fn missing_originals_are_added_back_once() {
        let (_folder, saved) = saved();
        saved.save(two()).unwrap();
        let all = saved.add_originals("default").unwrap();
        // The name stays as the user has it, and so does the other pack.
        assert_eq!(all.0[0].name, "Mine");
        assert_eq!(all.0[1], two().0[1]);
        let original = &Packs::original().0[0].ideas;
        assert_eq!(all.0[0].ideas.people[..2], few().people);
        assert_eq!(all.0[0].ideas.people.len(), original.people.len() + 1);
        assert_eq!(saved.add_originals("default").unwrap(), all);

        // A pack that was deleted comes back whole.
        let all = saved.add_originals("travel").unwrap();
        assert_eq!(all.0[2], Packs::original().0[1]);
        assert_eq!(saved.load().unwrap(), all);
        let unknown = saved.add_originals(MARRIAGE);
        assert!(matches!(unknown, Err(IdeasError::UnknownPack)));
        // There is no reason to start over.
        assert_eq!(saved.start_over().unwrap(), all);
    }

    #[test]
    fn an_unreadable_file_is_never_overwritten() {
        for json in [
            "{",
            "{}",
            r#"{"format": 3, "packs": []}"#,
            r#"{"format": 2, "packs": []}"#,
            r#"{"format": 1, "people": ["a", "a"], "places": ["b"], "situations": ["c"]}"#,
        ] {
            let (_folder, saved) = saved();
            files::save(&saved.path, json).unwrap();
            for result in [
                saved.load(),
                saved.save(two()),
                saved.create_pack("Work".into()),
                saved.add_originals("default"),
            ] {
                assert!(matches!(result, Err(IdeasError::Unreadable(_))));
            }
            assert_eq!(std::fs::read_to_string(&saved.path).unwrap(), json);
            assert_eq!(saved.load_or_original(), Packs::original());

            // Starting over keeps it under another name.
            assert_eq!(saved.start_over().unwrap(), Packs::original());
            assert_eq!(saved.load().unwrap(), Packs::original());
            let files = std::fs::read_dir(saved.path.parent().unwrap()).unwrap();
            let texts = files.map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap());
            assert!(texts.into_iter().any(|text| text == json));
        }
    }
}
