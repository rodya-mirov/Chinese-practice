//! Every story and its conversation, each in a JSON file of its own.
//!
//! The files are sorted into folders by month, and their names begin with the time the chat
//! started: `2026-12/2026-12-26T14-40-17Z_<id>.json`. Sorting the names therefore sorts the
//! chats, without opening any of them. Folders and names are in UTC.

use std::io;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Message, Model, Sender, Story, files};

/// The version of the file format that this app writes, and the newest it can read.
const FORMAT: u32 = 1;

/// A story and the conversation about it, as it is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Chat {
    format: u32,
    pub id: Uuid,
    pub story: SavedStory,
    pub messages: Vec<SavedMessage>,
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
}

impl Chat {
    pub fn new(story: Story, model: Model) -> Self {
        Self {
            format: FORMAT,
            id: Uuid::new_v4(),
            story: SavedStory {
                id: Uuid::new_v4(),
                at: Utc::now(),
                model: model.id.into(),
                title: story.title,
                text: story.text,
            },
            messages: Vec::new(),
        }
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
        });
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
        let messages = self.messages.iter().map(|message| Message {
            sender: message.sender,
            text: message.text.clone(),
        });
        std::iter::once(story).chain(messages).collect()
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

#[cfg(test)]
mod tests;
