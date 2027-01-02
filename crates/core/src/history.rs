//! Every story and its conversation, each in a JSON file of its own.
//!
//! The files are sorted into folders by month, and their names begin with the time the chat
//! started: `2026-12/2026-12-26T14-40-17Z_<id>.json`. Sorting the names therefore sorts the
//! chats, without opening any of them. Folders and names are in UTC.

use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::{
    CardId, Construction, Dialect, GrammarLevel, Message, Model, Sender, Story, StoryOptions,
    StoryRequest, WordLevel, files,
    prompts::{self, About, Premise},
};

/// The version of the file format that this app writes, and the newest it can read.
///
/// 2 added the story options. Chats without them are in standard Mandarin.
/// 3 added the words to practise.
/// 4 added the practising of a chat. At first that was only `practised`, for less than an hour.
/// 5 added the levels of the story's words and grammar to its options.
/// 6 added the premise of the story, and the prompt that asked for it.
/// 7 added the pack of the premise.
/// 8 added the premise in the user's own words.
/// 9 added the construction to practise.
/// 10 added the construction's flashcard to the practising of a chat.
///
/// Fields are never renamed or given another meaning or shape, because people have files with the
/// old ones. See `saved/README.md` for how to change the format.
const FORMAT: u32 = 10;

/// Fields that this version doesn't know. They are kept when the file is saved again.
pub type Unknown = Map<String, Value>;

/// A story and the conversation about it, as it is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Chat {
    format: u32,
    pub id: Uuid,
    /// What the story was asked to be like.
    #[serde(default = "first_options")]
    pub options: ChatOptions,
    /// The words to practise that the story was asked to use.
    #[serde(default)]
    pub words: Vec<String>,
    /// The construction to practise that the story was asked to use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construction: Option<SavedConstruction>,
    /// What the story was asked to be about, if that was drawn. None in chats from before it was
    /// kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub premise: Option<SavedPremise>,
    /// What the story was asked to be about, if the user wrote that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_premise: Option<String>,
    /// How the story was asked for. None in chats from before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<SavedPrompt>,
    /// The one time that its words are practised. None until that starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice: Option<SavedPractice>,
    /// What the first version of format 4 had instead: when the practising started, which marked
    /// the chat as done. Only read, and turned into `practice` by [`Self::convert`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    practised: Option<DateTime<Utc>>,
    pub story: SavedStory,
    pub messages: Vec<SavedMessage>,
    #[serde(flatten)]
    unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ChatOptions {
    #[serde(flatten)]
    pub story: StoryOptions,
    #[serde(flatten)]
    unknown: Unknown,
}

impl From<StoryOptions> for ChatOptions {
    fn from(story: StoryOptions) -> Self {
        Self {
            story,
            unknown: Unknown::new(),
        }
    }
}

/// Those of chats from before there were any.
fn first_options() -> ChatOptions {
    let options = StoryOptions {
        dialect: Dialect::Standard,
        review_words: 0,
        vocabulary: WordLevel::Hsk1,
        grammar: GrammarLevel::Beginner,
    };
    options.into()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedConstruction {
    pub id: String,
    /// The pattern as it was then, because the list can change.
    pub pattern: String,
    /// The sentence of the story that uses it. None if none was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sentence: Option<String>,
    #[serde(flatten)]
    unknown: Unknown,
}

impl SavedConstruction {
    /// The story has to have the sentence that the model says it has.
    fn new(construction: &Construction, story: &Story) -> Self {
        let sentence = story.construction_sentence.as_deref();
        let around = |c: char| c.is_whitespace() || "“”\"‘’「」".contains(c);
        let sentence = sentence.map(|sentence| sentence.trim_matches(around));
        let found =
            sentence.filter(|sentence| !sentence.is_empty() && story.text.contains(sentence));
        if found.is_none() {
            log::info!("the story’s use of {} wasn’t found", construction.pattern);
        }
        Self {
            id: construction.id.clone(),
            pattern: construction.pattern.clone(),
            sentence: found.map(Into::into),
            unknown: Unknown::new(),
        }
    }
}

/// What was drawn at random for a story to be about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedPremise {
    pub person: String,
    pub place: String,
    pub situation: String,
    /// The name that the pack had then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<String>,
    #[serde(flatten)]
    unknown: Unknown,
}

impl From<Premise> for SavedPremise {
    fn from(premise: Premise) -> Self {
        Self {
            person: premise.person,
            place: premise.place,
            situation: premise.situation,
            pack: premise.pack,
            unknown: Unknown::new(),
        }
    }
}

/// Everything the model was told when it was asked for a story, word for word. It is only kept to
/// look at. Replies are asked for with the prompts of the day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedPrompt {
    pub messages: Vec<SavedPromptMessage>,
    /// What the answer's title and text should hold.
    pub title_description: String,
    pub text_description: String,
    /// What the sentence with the construction should be, if there was one to practise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construction_description: Option<String>,
    #[serde(flatten)]
    unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedPromptMessage {
    pub role: String,
    pub content: String,
    #[serde(flatten)]
    unknown: Unknown,
}

impl SavedPrompt {
    pub fn new(request: &StoryRequest) -> Self {
        let messages = prompts::for_story(request).into_iter();
        let messages = messages.map(|message| SavedPromptMessage {
            role: message.role.into(),
            content: message.content,
            unknown: Unknown::new(),
        });
        Self {
            messages: messages.collect(),
            title_description: prompts::title_description(),
            text_description: prompts::text_description(),
            construction_description: request
                .construction
                .as_ref()
                .map(|_| prompts::construction_description()),
            unknown: Unknown::new(),
        }
    }
}

/// The practising of a chat, which can be interrupted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedPractice {
    pub started: DateTime<Utc>,
    /// The words that got a card, in order. Which of them are done is in the vocabulary's reviews.
    pub cards: Vec<String>,
    /// The id of the construction that got a card, which comes before the words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished: Option<DateTime<Utc>>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl SavedPractice {
    /// Every card, in order.
    pub(crate) fn card_ids(&self) -> impl Iterator<Item = CardId> {
        let construction = self.construction.iter().cloned().map(CardId::Construction);
        construction.chain(self.cards.iter().cloned().map(CardId::Word))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedStory {
    pub id: Uuid,
    /// When it arrived, which is when the chat started.
    pub at: DateTime<Utc>,
    /// The id of the model that wrote it.
    pub model: String,
    pub title: String,
    pub text: String,
    #[serde(flatten)]
    unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedMessage {
    pub id: Uuid,
    pub at: DateTime<Utc>,
    pub sender: Sender,
    /// The id of the model that wrote it. The user's own messages have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub text: String,
    #[serde(flatten)]
    unknown: Unknown,
}

impl Chat {
    pub fn new(story: Story, request: StoryRequest, model: Model) -> Self {
        let prompt = SavedPrompt::new(&request);
        let construction = request.construction.as_ref();
        let construction = construction.map(|asked| SavedConstruction::new(asked, &story));
        let (premise, custom_premise) = match request.about {
            About::Drawn(premise) => (Some(premise.into()), None),
            About::Custom(custom) => (None, Some(custom)),
        };
        Self {
            format: FORMAT,
            id: Uuid::new_v4(),
            options: request.options.into(),
            words: request.words,
            construction,
            premise,
            custom_premise,
            prompt: Some(prompt),
            practice: None,
            practised: None,
            story: SavedStory {
                id: Uuid::new_v4(),
                at: Utc::now(),
                model: model.id.into(),
                title: story.title,
                text: story.text,
                unknown: Unknown::new(),
            },
            messages: Vec::new(),
            unknown: Unknown::new(),
        }
    }

    /// Turns what older versions saved into what this one uses. The file only changes when the
    /// chat is next saved.
    fn convert(&mut self) {
        // Whatever is saved from here on has the newest fields, and an older app would lose them.
        self.format = FORMAT;
        // If it was practised again since, that counts, and the old mark just stays in the file.
        if self.practice.is_none()
            && let Some(at) = self.practised.take()
        {
            self.practice = Some(SavedPractice {
                started: at,
                finished: Some(at),
                ..SavedPractice::default()
            });
        }
    }

    /// Does nothing if it was started before.
    pub fn start_practice(&mut self, practice: SavedPractice) {
        self.practice.get_or_insert(practice);
    }

    pub fn add_user_message(&mut self, text: String) {
        self.add(Sender::User, None, text);
    }

    pub fn add_reply(&mut self, text: String, model: Model) {
        self.add(Sender::App, Some(model.id.into()), text);
    }

    fn add(&mut self, sender: Sender, model: Option<String>, text: String) {
        self.messages.push(SavedMessage {
            id: Uuid::new_v4(),
            at: Utc::now(),
            sender,
            model,
            text,
            unknown: Unknown::new(),
        });
    }

    pub fn practised(&self) -> bool {
        let practice = self.practice.as_ref();
        practice.is_some_and(|practice| practice.finished.is_some())
    }

    /// The names of the fields that this version doesn't know.
    fn unknown_fields(&self) -> Vec<&str> {
        let construction = self.construction.iter().map(|asked| &asked.unknown);
        let premise = self.premise.iter().map(|premise| &premise.unknown);
        let prompt = self.prompt.iter().flat_map(|prompt| {
            let messages = prompt.messages.iter().map(|message| &message.unknown);
            std::iter::once(&prompt.unknown).chain(messages)
        });
        let practice = self.practice.iter().map(|practice| &practice.unknown);
        let messages = self.messages.iter().map(|message| &message.unknown);
        [&self.unknown, &self.options.unknown, &self.story.unknown]
            .into_iter()
            .chain(construction)
            .chain(premise)
            .chain(prompt)
            .chain(practice)
            .chain(messages)
            .flat_map(|unknown| unknown.keys().map(String::as_str))
            .collect()
    }

    /// Whether the last message is the user's and has no reply yet.
    pub fn unanswered(&self) -> bool {
        self.messages
            .last()
            .is_some_and(|message| message.sender == Sender::User)
    }

    /// What a model is given to continue from.
    pub fn conversation(&self) -> Vec<Message> {
        let story = Message {
            sender: Sender::App,
            // With the title, so that the model can be asked about it.
            text: format!("{}\n\n{}", self.story.title, self.story.text),
        };
        std::iter::once(story).chain(self.messages()).collect()
    }

    /// Everything after the story.
    pub fn messages(&self) -> impl Iterator<Item = Message> {
        self.messages.iter().map(|message| Message {
            sender: message.sender,
            text: message.text.clone(),
        })
    }
}

/// The folder that the chats are kept in.
pub struct History {
    folder: PathBuf,
}

impl History {
    /// The folder is created when the first chat is saved.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    /// Adds the chat, or replaces its earlier version.
    pub(crate) fn save(&self, chat: &Chat) -> io::Result<()> {
        let mut json = serde_json::to_string_pretty(chat)?;
        json.push('\n');
        files::save(&self.path(chat), &json)
    }

    /// Every chat that can be read, in no particular order. The others are logged and skipped.
    pub(crate) fn all(&self) -> io::Result<Vec<Chat>> {
        let read = |path: PathBuf| {
            self.read(&path)
                .inspect_err(|error| log::warn!("Skipped the chat in {}: {error}", path.display()))
                .ok()
        };
        Ok(self.files()?.into_iter().filter_map(read).collect())
    }

    /// `None` if there is no such chat.
    pub(crate) fn load(&self, id: Uuid) -> io::Result<Option<Chat>> {
        let end = format!("_{id}.json");
        let named = |path: &PathBuf| path.to_string_lossy().ends_with(&end);
        let mut problem = None;
        // There can be several, such as when a whole month was copied. Only one is in its place.
        for path in self.files()?.into_iter().filter(named) {
            match self.read(&path) {
                Ok(chat) => return Ok(Some(chat)),
                Err(error) => problem = Some(error),
            }
        }
        problem.map_or(Ok(None), Err)
    }

    fn files(&self) -> io::Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        for month in entries(&self.folder)? {
            if month.is_dir() {
                match entries(&month) {
                    Ok(chats) => files.extend(chats),
                    Err(error) => log::warn!("Skipped the chats in {}: {error}", month.display()),
                }
            }
        }
        files.retain(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        });
        Ok(files)
    }

    fn read(&self, path: &Path) -> io::Result<Chat> {
        let mut chat: Chat = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        // Saving it again would lose whatever the newer version added.
        if chat.format > FORMAT {
            return Err(io::Error::other(
                "it was made by a newer version of the app",
            ));
        }
        // Such as a copy, which would be a second chat with the same id.
        if self.path(&chat) != path {
            return Err(io::Error::other("its name doesn’t match what is in it"));
        }
        chat.convert();
        let unknown = chat.unknown_fields();
        if !unknown.is_empty() {
            let (path, names) = (path.display(), unknown.join(", "));
            log::warn!("The chat in {path} has fields that this version doesn’t know: {names}");
        }
        Ok(chat)
    }

    fn path(&self, chat: &Chat) -> PathBuf {
        let started = chat.story.at;
        self.folder
            .join(started.format("%Y-%m").to_string())
            .join(format!(
                "{}_{}.json",
                started.format("%Y-%m-%dT%H-%M-%SZ"),
                chat.id
            ))
    }
}

/// What is in a folder. Nothing, if it doesn't exist.
fn entries(folder: &Path) -> io::Result<Vec<PathBuf>> {
    match std::fs::read_dir(folder) {
        Ok(entries) => entries.map(|entry| Ok(entry?.path())).collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests;
