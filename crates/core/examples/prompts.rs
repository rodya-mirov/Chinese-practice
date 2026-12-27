//! Prints everything a model is told, for a new story and for a reply. Needs no API key, sends
//! nothing and costs nothing. The premise is picked at random, as it is in the app.
//!
//! `cargo run -p chinese-practice-core --example prompts`

use chinese_practice_core::{Message, Sender, prompts};

fn main() {
    println!("# A new story");
    print(&prompts::for_story());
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
    print(&prompts::for_reply(&[
        message(Sender::App, "(the story’s title)\n\n(the story)"),
        message(Sender::User, "(your first message)"),
        message(Sender::App, "(the reply)"),
        message(Sender::User, "(your newest message)"),
    ]));
}

fn print(messages: &[prompts::Message]) {
    for message in messages {
        section(message.role, &message.content);
    }
}

fn section(name: &str, text: &str) {
    println!("\n## {name}\n\n{text}");
}
