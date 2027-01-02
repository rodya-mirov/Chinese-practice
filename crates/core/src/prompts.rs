//! Everything the model is told, in one place.
//!
//! The wording is in the text files in `prompts/`, which are built into the app. The end of a
//! file is trimmed. In the lists in `ideas/`, each line is one choice. Those are only where the
//! user's own packs start, which `ideas.rs` keeps.
//!
//! To see all of it put together: `cargo run -p chinese-practice-core --example prompts`
//!
//! To read some stories after a change: `cargo run -p chinese-practice-core --example stories`

use serde::Serialize;

use crate::{Dialect, GrammarLevel, Sender, StoryOptions, StoryRequest, WordLevel};

const SYSTEM: &str = include_str!("prompts/system.txt");
const PREMISE: &str = include_str!("prompts/premise.txt");
const CUSTOM_PREMISE: &str = include_str!("prompts/custom-premise.txt");
const TITLE_DESCRIPTION: &str = include_str!("prompts/story-title.txt");
const TEXT_DESCRIPTION: &str = include_str!("prompts/story-text.txt");
const CONSTRUCTION_DESCRIPTION: &str = include_str!("prompts/story-construction.txt");

/// The parts of the prompts that depend on the options.
struct Wording {
    /// Written for each dialect by itself. When 东北话 was only a paragraph added to the standard
    /// request, the stories read like standard Mandarin with some words replaced.
    story_request: &'static str,
    /// How hard its words can be.
    words: &'static str,
    /// How hard its grammar can be, and how many sentences that makes.
    grammar: &'static str,
    /// Asks for the words to practise, if there are any.
    review_words: &'static str,
    /// Asks for the construction to practise, if there is one.
    construction: &'static str,
    /// How to write Chinese in the conversation, as an item of the system prompt's list. It refers
    /// to the story's levels without naming them, because the request is replayed with every reply.
    conversation: &'static str,
}

fn wording(options: &StoryOptions) -> Wording {
    match options.dialect {
        Dialect::Standard => Wording {
            story_request: include_str!("prompts/standard/story-request.txt"),
            words: match options.vocabulary {
                WordLevel::ExtremelyBasic => {
                    include_str!("prompts/standard/words/extremely-basic.txt")
                }
                WordLevel::Hsk1 => include_str!("prompts/standard/words/hsk-1.txt"),
                WordLevel::Hsk2 => include_str!("prompts/standard/words/hsk-2.txt"),
                WordLevel::Hsk3 => include_str!("prompts/standard/words/hsk-3.txt"),
                WordLevel::Unrestricted => include_str!("prompts/standard/words/unrestricted.txt"),
            },
            grammar: match options.grammar {
                GrammarLevel::Beginner => include_str!("prompts/standard/grammar/beginner.txt"),
                GrammarLevel::Unrestricted => {
                    include_str!("prompts/standard/grammar/unrestricted.txt")
                }
            },
            review_words: include_str!("prompts/standard/review-words.txt"),
            construction: include_str!("prompts/standard/construction.txt"),
            conversation: include_str!("prompts/standard/conversation.txt"),
        },
        Dialect::Dongbei => Wording {
            story_request: include_str!("prompts/dongbei/story-request.txt"),
            words: match options.vocabulary {
                WordLevel::ExtremelyBasic => {
                    include_str!("prompts/dongbei/words/extremely-basic.txt")
                }
                WordLevel::Hsk1 => include_str!("prompts/dongbei/words/hsk-1.txt"),
                WordLevel::Hsk2 => include_str!("prompts/dongbei/words/hsk-2.txt"),
                WordLevel::Hsk3 => include_str!("prompts/dongbei/words/hsk-3.txt"),
                WordLevel::Unrestricted => include_str!("prompts/dongbei/words/unrestricted.txt"),
            },
            grammar: match options.grammar {
                GrammarLevel::Beginner => include_str!("prompts/dongbei/grammar/beginner.txt"),
                GrammarLevel::Unrestricted => {
                    include_str!("prompts/dongbei/grammar/unrestricted.txt")
                }
            },
            review_words: include_str!("prompts/dongbei/review-words.txt"),
            construction: include_str!("prompts/dongbei/construction.txt"),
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

/// What a story should be about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum About {
    Drawn(Premise),
    /// In the user's own words.
    Custom(String),
}

impl From<Premise> for About {
    fn from(premise: Premise) -> Self {
        Self::Drawn(premise)
    }
}

/// One of each of the ideas. Without them, nearly every story is about a grandparent or a pet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Premise {
    pub person: String,
    pub place: String,
    pub situation: String,
    /// The name of the pack that they were drawn from. Not known for older stories.
    pub pack: Option<String>,
}

/// Asks for a new story.
pub fn for_story(request: &StoryRequest) -> Vec<Message> {
    let mut messages = opening(&request.options);
    let text = &mut messages[1].content;
    if !request.words.is_empty() {
        let words = request.words.join("、");
        let template = wording(&request.options).review_words;
        text.push_str("\n\n");
        text.push_str(&fill(template, &[("words", &words)]));
    }
    if let Some(construction) = &request.construction {
        let values = [
            ("pattern", construction.pattern.as_str()),
            ("meaning", construction.meaning.as_str()),
            ("example", construction.example.as_str()),
        ];
        text.push_str("\n\n");
        text.push_str(&fill(wording(&request.options).construction, &values));
    }
    text.push_str("\n\n");
    text.push_str(&match &request.about {
        About::Drawn(drawn) => premise(drawn),
        About::Custom(custom) => fill(CUSTOM_PREMISE, &[("custom", custom)]),
    });
    messages
}

/// Says what a story should be about, at the end of the request, if it was drawn.
pub fn premise(premise: &Premise) -> String {
    let values = [
        ("person", premise.person.as_str()),
        ("place", premise.place.as_str()),
        ("situation", premise.situation.as_str()),
    ];
    fill(PREMISE, &values)
}

/// Asks for the next reply. `history` starts with the story and ends with the user's newest
/// message. The request for the story is replayed in front of it, without the premise and what
/// to practise, so `options` have to be those that the story was written with.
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

/// What the answer's `construction_sentence` should hold. Sent with the request for a story that
/// has a construction to practise.
pub fn construction_description() -> String {
    fill(CONSTRUCTION_DESCRIPTION, &[])
}

fn opening(options: &StoryOptions) -> Vec<Message> {
    let wording = wording(options);
    let chinese = wording.conversation.trim_end();
    let levels = [
        ("words", wording.words.trim_end()),
        ("grammar", wording.grammar.trim_end()),
    ];
    vec![
        Message::new("system", fill(SYSTEM, &[("chinese", chinese)])),
        Message::new("user", fill(wording.story_request, &levels)),
    ]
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
