//! Everything the model is told, in one place.
//!
//! The wording is in the text files in `prompts/`, which are built into the app. The end of a
//! file is trimmed. In the lists, such as `people.txt`, each line is one choice.
//!
//! To see all of it put together: `cargo run -p chinese-practice-core --example prompts`
//!
//! To read some stories after a change: `cargo run -p chinese-practice-core --example stories`

use serde::Serialize;

use crate::{Dialect, Sender, StoryOptions};

const SYSTEM: &str = include_str!("prompts/system.txt");
const STORY_REQUEST: &str = include_str!("prompts/story-request.txt");
const PREMISE: &str = include_str!("prompts/premise.txt");
const TITLE_DESCRIPTION: &str = include_str!("prompts/story-title.txt");
const TEXT_DESCRIPTION: &str = include_str!("prompts/story-text.txt");

// All of these can be told in very simple words.
const PEOPLE: &str = include_str!("prompts/people.txt");
const PLACES: &str = include_str!("prompts/places.txt");
const SITUATIONS: &str = include_str!("prompts/situations.txt");

/// What a dialect adds to the prompts.
struct Wording {
    /// A paragraph of the story request. Empty if it needs nothing more.
    story: &'static str,
    /// How to write Chinese in the conversation, as an item of the system prompt's list.
    conversation: &'static str,
}

fn wording(dialect: Dialect) -> Wording {
    match dialect {
        Dialect::Standard => Wording {
            story: "",
            conversation: include_str!("prompts/standard/conversation.txt"),
        },
        Dialect::Dongbei => Wording {
            story: include_str!("prompts/dongbei/story.txt"),
            conversation: include_str!("prompts/dongbei/conversation.txt"),
        },
    }
}

/// A message in the form a model is sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    /// `system`, `user` or `assistant`.
    pub role: &'static str,
    pub content: String,
}

impl Message {
    fn new(role: &'static str, content: String) -> Self {
        Self { role, content }
    }
}

/// Asks for a new story, with a random premise. Without one, nearly every story is about a
/// grandparent or a pet.
pub fn for_story(options: &StoryOptions) -> Vec<Message> {
    let premise = fill(
        PREMISE,
        &[
            ("person", pick(PEOPLE)),
            ("place", pick(PLACES)),
            ("situation", pick(SITUATIONS)),
        ],
    );
    let mut messages = opening(options);
    let request = &mut messages[1].content;
    *request = format!("{request}\n\n{premise}");
    messages
}

/// Asks for the next reply. `history` starts with the story and ends with the user's newest
/// message. The request for the story is replayed in front of it, without the premise, so `options`
/// have to be those that the story was written with.
pub fn for_reply(options: &StoryOptions, history: &[crate::Message]) -> Vec<Message> {
    let mut messages = opening(options);
    messages.extend(history.iter().map(|message| {
        let role = match message.sender {
            Sender::User => "user",
            Sender::App => "assistant",
        };
        Message::new(role, message.text.clone())
    }));
    messages
}

/// What the answer's `title` should hold. Sent with the request for a story.
pub fn title_description() -> String {
    fill(TITLE_DESCRIPTION, &[])
}

/// What the answer's `text` should hold. Sent with the request for a story.
pub fn text_description() -> String {
    fill(TEXT_DESCRIPTION, &[])
}

fn opening(options: &StoryOptions) -> Vec<Message> {
    let wording = wording(options.dialect);
    let dialect = match wording.story {
        "" => String::new(),
        story => format!("\n\n{}", story.trim_end()),
    };
    let chinese = wording.conversation.trim_end();
    vec![
        Message::new("system", fill(SYSTEM, &[("chinese", chinese)])),
        Message::new("user", fill(STORY_REQUEST, &[("dialect", &dialect)])),
    ]
}

fn pick(list: &'static str) -> &'static str {
    let options: Vec<_> = list.lines().collect();
    options[fastrand::usize(..options.len())]
}

/// Replaces each `{{name}}` in a template with its value.
///
/// Panics unless the names in the template are exactly those given. Templates are built in and
/// the tests fill every one, so a mistake is caught there.
fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::new();
    let mut used = Vec::new();
    let mut rest = template.trim_end();
    // In one pass, so that braces inside a value are left alone.
    while let Some((before, after)) = rest.split_once("{{") {
        let (name, after) = after
            .split_once("}}")
            .expect("a placeholder in a prompt has no end");
        let (_, value) = values
            .iter()
            .find(|(known, _)| *known == name)
            .unwrap_or_else(|| panic!("a prompt has an unknown placeholder: {name}"));
        filled.push_str(before);
        filled.push_str(value);
        used.push(name);
        rest = after;
    }
    filled.push_str(rest);
    for (name, _) in values {
        assert!(used.contains(name), "a prompt has no placeholder: {name}");
    }
    filled
}

#[cfg(test)]
mod tests;
