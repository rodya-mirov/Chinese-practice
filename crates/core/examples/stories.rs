//! Prints new stories, for judging the prompts. Uses the app's saved API key.
//! What it spends is added to the app's spending record, as test usage.
//!
//! `cargo run -p chinese-practice-core --example stories -- 10`
//!
//! They are in standard Mandarin from the default model, unless a dialect or part of a model's name
//! is given: `-- 10 dongbei sonnet`

#[cfg(target_vendor = "apple")]
mod shared;

#[cfg(target_vendor = "apple")]
#[tokio::main(flavor = "current_thread")]
async fn main() {
    use std::sync::Arc;
    use std::time::Instant;

    use chinese_practice_core::{Dialect, Model, Provider, StoryOptions};
    use tokio::task::JoinSet;

    let mut count = 3;
    let mut options = StoryOptions::default();
    let mut model = Model::DEFAULT;
    for arg in std::env::args().skip(1) {
        if let Ok(number) = arg.parse::<u32>() {
            count = number;
        } else if let Some(dialect) = Dialect::find(&arg) {
            options.dialect = dialect;
        } else {
            let named = Model::ALL.iter().find(|model| model.id.contains(&arg));
            model = *named.expect("the argument is a number, a dialect or a model");
        }
    }
    let provider = Arc::new(shared::provider());
    let mut stories = JoinSet::new();
    for _ in 0..count {
        let provider = provider.clone();
        let options = options.clone();
        stories.spawn(async move {
            let start = Instant::now();
            (
                provider.story(model, &options).await,
                start.elapsed().as_secs_f32(),
            )
        });
    }
    let mut number = 0;
    while let Some(finished) = stories.join_next().await {
        let (story, seconds) = finished.unwrap();
        number += 1;
        match story {
            Ok(story) => {
                let characters = story.text.chars().filter(|c| is_chinese(*c)).count();
                println!(
                    "{number}. {} ({characters} characters, {seconds:.1}s)\n\n{}\n",
                    story.title, story.text
                );
            }
            Err(error) => println!("{number}. Failed: {error}\n"),
        }
    }
}

#[cfg(target_vendor = "apple")]
fn is_chinese(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

#[cfg(not(target_vendor = "apple"))]
fn main() {
    eprintln!("This reads the API key from the macOS Keychain, so it only runs on a Mac.");
}
