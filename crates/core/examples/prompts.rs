//! Prints everything a model is told, for a new story and for a reply. Needs no API key, sends
//! nothing and costs nothing. The premise is drawn from the ideas that come with the app.
//!
//! `cargo run -p chinese-practice-core --example prompts`
//!
//! For a story in dialect, name it: `-- dongbei`. For other levels, `-- words=hsk-3
//! grammar=unrestricted`.

use chinese_practice_core::{
    Dialect, GrammarLevel, Message, Sender, StoryOptions, StoryRequest, WordLevel, prompts,
};

fn main() {
    let mut options = StoryOptions::default();
    for arg in std::env::args().skip(1) {
        if let Some(id) = arg.strip_prefix("words=") {
            options.vocabulary = WordLevel::find(id).expect("there is such a word level");
        } else if let Some(id) = arg.strip_prefix("grammar=") {
            options.grammar = GrammarLevel::find(id).expect("there is such a grammar level");
        } else {
            options.dialect = Dialect::find(&arg).expect("the argument is a dialect or a level");
        }
    }
    let words = ["(a word to practise)", "(another)"].map(String::from);
    let request = StoryRequest::new(options.clone(), words.into(), prompts::Premise::original());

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
