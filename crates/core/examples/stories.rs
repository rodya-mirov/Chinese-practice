//! Prints stories from the default model, for judging the prompts. Uses the app's saved API key.
//! What it spends isn't added to the app's spending record.
//!
//! `cargo run -p chinese-practice-core --example stories -- 10`

#[cfg(target_vendor = "apple")]
#[tokio::main(flavor = "current_thread")]
async fn main() {
    use std::sync::Arc;
    use std::time::Instant;

    use chinese_practice_core::{KeychainKeyStore, Model, OpenRouterProvider, Provider};
    use tokio::task::JoinSet;

    /// The app's identifier, from `tauri.conf.json`.
    const SERVICE: &str = "com.rodya-mirov.chinese-practice";

    let count: u32 = std::env::args().nth(1).map_or(3, |arg| {
        arg.parse().expect("the argument is how many stories")
    });
    let provider = Arc::new(OpenRouterProvider::new(
        Arc::new(KeychainKeyStore::new(SERVICE)),
        None,
    ));
    let mut stories = JoinSet::new();
    for _ in 0..count {
        let provider = provider.clone();
        stories.spawn(async move {
            let start = Instant::now();
            (
                provider.story(Model::DEFAULT).await,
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
