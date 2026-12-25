//! Prints stories from the real model, for judging the prompts. Uses the app's saved API key.
//!
//! `cargo run -p chinese-practice-core --example stories -- 10`

#[cfg(target_vendor = "apple")]
#[tokio::main(flavor = "current_thread")]
async fn main() {
    use std::sync::Arc;
    use std::time::Instant;

    use chinese_practice_core::{KeychainKeyStore, OpenRouterProvider, Provider};

    /// The app's identifier, from `tauri.conf.json`.
    const SERVICE: &str = "com.rodya-mirov.chinese-practice";

    let count = std::env::args().nth(1).map_or(3, |arg| {
        arg.parse().expect("the argument is how many stories")
    });
    let provider = OpenRouterProvider::new(Arc::new(KeychainKeyStore::new(SERVICE)));
    for number in 1..=count {
        let start = Instant::now();
        match provider.story().await {
            Ok(story) => {
                let characters = story.text.chars().filter(|c| is_chinese(*c)).count();
                let seconds = start.elapsed().as_secs_f32();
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
