//! Prints everything a model is told, for a new story and for a reply. Needs no API key, sends
//! nothing and costs nothing. The premise is picked at random, as it is in the app.
//!
//! `cargo run -p chinese-practice-core --example prompts`
//!
//! For a story in dialect, name it: `-- dongbei`

use chinese_practice_core::{Dialect, Message, Sender, StoryOptions, StoryRequest, prompts};

fn main() {
    let dialect = std::env::args().nth(1).map_or(Dialect::Standard, |id| {
        Dialect::find(&id).expect("the argument is a dialect")
    });
    let options = StoryOptions {
        dialect,
        ..StoryOptions::default()
    };
    let words = ["(a word to practise)", "(another)"].map(String::from);
    let request = StoryRequest::new(options.clone(), words.into());

    println!("# A new story");
    print(&prompts::for_story(&request));
    section(
        "description of the answer’s title",
        &prompts::title_description(),
    );
    section(
        "description of the answer’s text",
        &prompts::text_description(),
    );

    println!("\n\n# A reply");
    let message = |sender, text: &str| Message {
        sender,
        text: text.into(),
    };
    print(&prompts::for_reply(
        &options,
        &[
            message(Sender::App, "(the story’s title)\n\n(the story)"),
            message(Sender::User, "(your first message)"),
            message(Sender::App, "(the reply)"),
            message(Sender::User, "(your newest message)"),
        ],
    ));
}

fn print(messages: &[prompts::Message]) {
    for message in messages {
        section(message.role, &message.content);
    }
}

fn section(name: &str, text: &str) {
    println!("\n## {name}\n\n{text}");
}
