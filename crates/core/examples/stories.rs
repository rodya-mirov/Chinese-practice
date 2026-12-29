//! Prints new stories, for judging the prompts. Uses the app's saved API key.
//! What it spends is added to the app's spending record, as test usage.
//!
//! `cargo run -p chinese-practice-core --example stories -- 10`
//!
//! They are in standard Mandarin from the default model, at the default levels, unless something
//! else is given: `-- 10 dongbei words=hsk-3 grammar=unrestricted sonnet sol`. Each model writes
//! that many in each dialect named. `levels` goes through the difficulties from the easiest to the
//! hardest instead, with that many stories for each: `-- 2 levels standard dongbei`.
//!
//! With `reply`, each story is followed by a reply in Chinese, which should keep to its level too.
//!
//! The stories are written one at a time, and the key is only read once. If the app has downloaded
//! its language data, each story says which of its words are above HSK 1, 2 and 3 of HSK 3.0.

#[cfg(target_vendor = "apple")]
#[path = "shared/language.rs"]
mod language;
#[cfg(target_vendor = "apple")]
mod shared;

#[cfg(target_vendor = "apple")]
#[tokio::main(flavor = "current_thread")]
async fn main() {
    use std::time::Instant;

    use chinese_practice_core::{
        Dialect, GrammarLevel, Message, Model, Provider, Sender, StoryOptions, StoryRequest,
        WordLevel,
    };

    let mut count = 3;
    let mut dialects = Vec::new();
    let mut vocabulary = None;
    let mut grammar = None;
    let mut all_levels = false;
    let mut models = Vec::new();
    let mut reply = false;
    for arg in std::env::args().skip(1) {
        if let Ok(number) = arg.parse::<u32>() {
            count = number;
        } else if let Some(dialect) = Dialect::find(&arg) {
            dialects.push(dialect);
        } else if arg == "reply" {
            reply = true;
        } else if arg == "levels" {
            all_levels = true;
        } else if let Some(id) = arg.strip_prefix("words=") {
            vocabulary = Some(WordLevel::find(id).expect("there is such a word level"));
        } else if let Some(id) = arg.strip_prefix("grammar=") {
            grammar = Some(GrammarLevel::find(id).expect("there is such a grammar level"));
        } else {
            let named = Model::ALL.iter().find(|model| model.id.contains(&arg));
            models.push(*named.expect("the argument is a number, a dialect, a level or a model"));
        }
    }
    let levels = if all_levels {
        assert!(
            vocabulary.is_none() && grammar.is_none(),
            "`levels` chooses the words and grammar itself, so leave out `words=` and `grammar=`"
        );
        vec![
            (WordLevel::ExtremelyBasic, GrammarLevel::Beginner),
            (WordLevel::Hsk1, GrammarLevel::Beginner),
            (WordLevel::Hsk2, GrammarLevel::Beginner),
            (WordLevel::Hsk3, GrammarLevel::Beginner),
            (WordLevel::Unrestricted, GrammarLevel::Unrestricted),
        ]
    } else {
        vec![(vocabulary.unwrap_or_default(), grammar.unwrap_or_default())]
    };
    if dialects.is_empty() {
        dialects.push(Dialect::default());
    }
    if models.is_empty() {
        models.push(Model::DEFAULT);
    }
    let splitter = language::data().splitter();
    if let Err(error) = &splitter {
        println!("Words aren’t compared with the HSK lists: {error}\n");
    }
    let provider = shared::provider();
    let mut number = 0;
    for model in models {
        for &dialect in &dialects {
            for &(vocabulary, grammar) in &levels {
                println!(
                    "# {}, {}, words: {}, grammar: {}\n",
                    model.name,
                    dialect.name(),
                    vocabulary.name(),
                    grammar.name()
                );
                for _ in 0..count {
                    number += 1;
                    let options = StoryOptions {
                        dialect,
                        vocabulary,
                        grammar,
                        ..StoryOptions::default()
                    };
                    let start = Instant::now();
                    let story = provider
                        .story(model, &StoryRequest::from(options.clone()))
                        .await;
                    let seconds = start.elapsed().as_secs_f32();
                    match story {
                        Ok(story) => {
                            println!(
                                "{number}. {} ({seconds:.1}s)\n\n{}\n",
                                story.title, story.text
                            );
                            measure(&story.text, splitter.as_ref().ok());
                            if reply {
                                let message = |sender, text: String| Message { sender, text };
                                let history = [
                                    message(
                                        Sender::App,
                                        format!("{}\n\n{}", story.title, story.text),
                                    ),
                                    message(Sender::User, "你喜欢这个故事吗？请用中文说。".into()),
                                ];
                                match provider.reply(model, &options, &history).await {
                                    Ok(reply) => println!("> {reply}\n"),
                                    Err(error) => println!("> failed: {error}\n"),
                                }
                            }
                        }
                        Err(error) => println!("{number}. failed: {error}\n"),
                    }
                }
            }
        }
    }
}

/// Prints how long a story and its sentences are, and its words above each level.
#[cfg(target_vendor = "apple")]
fn measure(text: &str, splitter: Option<&chinese_practice_core::Splitter>) {
    use std::collections::{BTreeSet, HashSet};

    use chinese_practice_core::{PieceKind, WordList};

    let characters = text.chars().filter(|c| is_chinese(*c)).count();
    let sentences = text
        .split(['。', '！', '？', '\n'])
        .filter(|sentence| sentence.chars().any(is_chinese))
        .count();
    println!("- {characters} characters in {sentences} sentences");
    let Some(splitter) = splitter else {
        println!();
        return;
    };
    let words: BTreeSet<_> = splitter
        .split(text)
        .into_iter()
        .filter(|piece| piece.kind == PieceKind::Word)
        .map(|piece| piece.text)
        .collect();
    for level in 1..=3 {
        let list = WordList::find("hsk-3.0", level).expect("the app has this list");
        let list: HashSet<_> = list.words().collect();
        let above: Vec<_> = words
            .iter()
            .copied()
            .filter(|word| !made_of(word, &list))
            .collect();
        println!(
            "- {} of {} different words aren’t in HSK {level}: {}",
            above.len(),
            words.len(),
            above.join(" ")
        );
    }
    println!();
}

/// Whether it is in the list, or a phrase of words that are, such as 一个 or 不是.
#[cfg(target_vendor = "apple")]
fn made_of(word: &str, list: &std::collections::HashSet<&str>) -> bool {
    word.is_empty()
        || word.char_indices().any(|(start, character)| {
            let (first, rest) = word.split_at(start + character.len_utf8());
            list.contains(first) && made_of(rest, list)
        })
}

#[cfg(target_vendor = "apple")]
fn is_chinese(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

#[cfg(not(target_vendor = "apple"))]
fn main() {
    eprintln!("This reads the API key from the macOS Keychain, so it only runs on a Mac.");
}
